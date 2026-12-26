//! Runs a chess engine as a separate program and talks to it.

mod uci;

use std::collections::HashMap;
use std::future::{Future, pending};
use std::path::Path;
use std::pin::pin;
use std::process::Stdio;
use std::time::Duration;

use cozy_chess::Move;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::time::timeout;

use self::uci::{Info, Message};
use crate::position::{self, Line};
use crate::score::Score;
use crate::{Error, Result};

const START_TIMEOUT: Duration = Duration::from_secs(20);

/// When the engine should stop thinking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    Nodes(u64),
    Millis(u64),
    /// Whichever comes first.
    DepthOrMillis(u32, u64),
    /// The engine divides its own time.
    Clock {
        white: u64,
        black: u64,
        white_increment: u64,
        black_increment: u64,
    },
}

/// One of the best moves with the line the engine expects to follow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub score: Score,
    /// In engine notation. It starts with the move itself.
    pub moves: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Thoughts {
    pub depth: u32,
    pub nodes_per_second: u32,
    /// Best first. Scores are from White's point of view.
    pub candidates: Vec<Candidate>,
}

#[derive(Clone, Debug)]
pub struct Answer {
    pub best: Move,
    pub thoughts: Thoughts,
}

pub struct Engine {
    pub name: String,
    input: ChildStdin,
    output: Lines<BufReader<ChildStdout>>,
    options: HashMap<&'static str, String>,
    /// Set while the engine owes an answer, also when the caller gave up waiting for it.
    thinking: bool,
    // Dropping the handle ends the program.
    _program: Child,
}

impl Engine {
    pub async fn start(path: &Path) -> Result<Self> {
        let mut command = Command::new(path);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // No console window.

        let mut program = command.spawn().map_err(|error| {
            Error::Engine(format!("could not start Stockfish ({error})"))
        })?;
        let input = program.stdin.take().expect("the input is a pipe");
        let output = program.stdout.take().expect("the output is a pipe");
        let mut engine = Self {
            name: String::new(),
            input,
            output: BufReader::new(output).lines(),
            options: HashMap::new(),
            thinking: false,
            _program: program,
        };
        timeout(START_TIMEOUT, engine.greet())
            .await
            .map_err(|_| Error::Engine("it did not answer in time".into()))??;
        Ok(engine)
    }

    async fn greet(&mut self) -> Result<()> {
        self.send("uci").await?;
        loop {
            match self.message().await? {
                Message::Name(name) => self.name = name,
                Message::UciOk => return self.wait_until_ready().await,
                _ => {}
            }
        }
    }

    async fn send(&mut self, command: &str) -> Result<()> {
        self.input
            .write_all(format!("{command}\n").as_bytes())
            .await
            .map_err(|error| Error::Engine(error.to_string()))
    }

    /// Safe to abandon halfway: no part of a line gets lost.
    async fn message(&mut self) -> Result<Message> {
        match self.output.next_line().await {
            Ok(Some(line)) => Ok(uci::parse(&line)),
            Ok(None) => Err(Error::Engine("it closed unexpectedly".into())),
            Err(error) => Err(Error::Engine(error.to_string())),
        }
    }

    async fn wait_until_ready(&mut self) -> Result<()> {
        self.send("isready").await?;
        while self.message().await? != Message::ReadyOk {}
        Ok(())
    }

    /// Ends a search whose caller stopped waiting, so that its answer is not mistaken
    /// for the answer to the next question.
    async fn settle(&mut self) -> Result<()> {
        if self.thinking {
            self.send("stop").await?;
            while !matches!(self.message().await?, Message::BestMove(_)) {}
            self.thinking = false;
        }
        Ok(())
    }

    pub async fn set_option(
        &mut self,
        name: &'static str,
        value: impl ToString,
    ) -> Result<()> {
        let value = value.to_string();
        if self.options.get(name) != Some(&value) {
            self.settle().await?;
            self.send(&format!("setoption name {name} value {value}")).await?;
            self.options.insert(name, value);
        }
        Ok(())
    }

    /// Forgets everything about the previous game.
    pub async fn new_game(&mut self) -> Result<()> {
        self.settle().await?;
        self.send("ucinewgame").await?;
        self.wait_until_ready().await
    }

    pub async fn search(&mut self, line: &Line, limit: Limit) -> Result<Answer> {
        self.search_until(line, limit, |_| {}, pending()).await
    }

    /// Thinks about the last position of `line` and reports each completed round of
    /// thought. When `stop` finishes first, the engine answers with what it has.
    pub async fn search_until(
        &mut self,
        line: &Line,
        limit: Limit,
        mut report: impl FnMut(&Thoughts),
        stop: impl Future<Output = ()>,
    ) -> Result<Answer> {
        let board = line.last();
        let legal_moves = position::legal_move_count(&board);
        if legal_moves == 0 {
            return Err(Error::Refused("The game is already over.".into()));
        }
        let wanted = self
            .options
            .get("MultiPV")
            .and_then(|count| count.parse().ok())
            .unwrap_or(1)
            .min(legal_moves);

        self.settle().await?;
        self.send(&position_command(line)).await?;
        self.thinking = true;
        self.send(&go_command(limit)).await?;

        let mut round: Vec<Candidate> = Vec::with_capacity(wanted);
        let mut thoughts = Thoughts::default();
        let mut stop = pin!(stop);
        let mut stopped = false;
        let best = loop {
            let message = tokio::select! {
                message = self.message() => message?,
                () = &mut stop, if !stopped => {
                    stopped = true;
                    self.send("stop").await?;
                    continue;
                }
            };
            match message {
                Message::Info(Info { rank, depth, nodes_per_second, score, moves }) => {
                    if rank == 1 {
                        round.clear();
                    }
                    // A line out of turn belongs to a round that was cut short.
                    if rank != round.len() + 1 || moves.is_empty() {
                        continue;
                    }
                    let score = score.for_white(board.side_to_move());
                    round.push(Candidate { score, moves });
                    if round.len() == wanted {
                        let candidates = std::mem::take(&mut round);
                        thoughts = Thoughts { depth, nodes_per_second, candidates };
                        report(&thoughts);
                    }
                }
                Message::BestMove(best) => break best,
                _ => {}
            }
        };
        self.thinking = false;

        let best = best.ok_or_else(|| Error::Engine("it found no move".into()))?;
        Ok(Answer { best: position::parse_uci(&board, &best)?, thoughts })
    }
}

fn position_command(line: &Line) -> String {
    let mut command = format!("position fen {}", line.start);
    if !line.moves.is_empty() {
        command.push_str(" moves");
        let mut board = line.start.clone();
        for &mv in &line.moves {
            command.push(' ');
            command.push_str(&position::uci(&board, mv));
            board.play_unchecked(mv);
        }
    }
    command
}

fn go_command(limit: Limit) -> String {
    match limit {
        Limit::Nodes(nodes) => format!("go nodes {nodes}"),
        Limit::Millis(millis) => format!("go movetime {millis}"),
        Limit::DepthOrMillis(depth, millis) => {
            format!("go depth {depth} movetime {millis}")
        }
        Limit::Clock { white, black, white_increment, black_increment } => format!(
            "go wtime {white} btime {black} winc {white_increment} binc {black_increment}"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::position::START_FEN;

    #[test]
    fn positions_are_sent_with_their_history() {
        let line = Line::parse(START_FEN, &["e2e4", "e7e5"]).unwrap();
        assert_eq!(
            position_command(&line),
            format!("position fen {START_FEN} moves e2e4 e7e5")
        );
    }

    #[test]
    fn castling_is_sent_the_way_engines_expect() {
        let line = Line::parse("4k3/8/8/8/8/8/8/4K2R w K - 0 1", &["e1h1"]).unwrap();
        assert!(position_command(&line).ends_with("moves e1g1"));
    }

    #[test]
    fn limits_become_go_commands() {
        assert_eq!(go_command(Limit::Nodes(5)), "go nodes 5");
        assert_eq!(go_command(Limit::DepthOrMillis(30, 900)), "go depth 30 movetime 900");
        let clock =
            Limit::Clock { white: 1, black: 2, white_increment: 3, black_increment: 4 };
        assert_eq!(go_command(clock), "go wtime 1 btime 2 winc 3 binc 4");
    }

    #[tokio::test]
    async fn a_missing_engine_is_reported() {
        let error = Engine::start(Path::new("/nowhere/stockfish")).await.err().unwrap();
        assert!(error.to_string().contains("could not start Stockfish"), "{error}");
    }
}
