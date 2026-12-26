//! The engine in its three roles: it advises, it plays against you, and it judges the
//! moves you made. Each role runs its own Stockfish, so they never wait for each other.

use std::path::{Path, PathBuf};
use std::time::Duration;

use cozy_chess::{Color, Move};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, watch};
use tokio::time::{Instant, sleep_until};
use ts_rs::TS;

use crate::engine::{Candidate, Engine, Limit, Thoughts};
use crate::position::{self, Line};
use crate::review::Verdict;
use crate::score::Score;
use crate::{Error, Result};

/// Advice improves quickly at first and slowly later. Past this point it only costs
/// battery.
const ADVICE_LIMIT: Limit = Limit::DepthOrMillis(34, 15_000);
/// The interface cannot show more than this many updates usefully.
const ADVICE_INTERVAL: Duration = Duration::from_millis(60);
const JUDGE_LIMIT: Limit = Limit::Nodes(600_000);

/// A question for the adviser. The interface picks `id` to recognise the answers.
#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AdviceRequest {
    pub id: u32,
    pub start_fen: String,
    pub moves: Vec<String>,
    /// How many of the best moves to look for.
    pub choices: u8,
}

/// What the adviser thinks at this moment.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Advice {
    pub id: u32,
    pub depth: u32,
    pub nodes_per_second: u32,
    /// Best move first.
    pub choices: Vec<Choice>,
    /// The engine has stopped thinking about this position.
    pub finished: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Choice {
    pub score: Score,
    /// The line in engine notation. It starts with the move itself.
    pub moves: Vec<String>,
    /// The same line for people.
    pub san: Vec<String>,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum AdviceEvent {
    Advice(Advice),
    Failed { id: u32, message: String },
}

/// How strong the opponent plays.
#[derive(Clone, Copy, Debug, Serialize, TS)]
#[ts(export)]
pub struct Level {
    pub id: u8,
    pub name: &'static str,
    /// The strength Stockfish aims for. Below 1320 it offers no such setting.
    pub elo: Option<u16>,
    #[serde(skip)]
    #[ts(skip)]
    style: Style,
}

#[derive(Clone, Copy, Debug)]
enum Style {
    /// Looks a few moves ahead and then picks among them. A higher tolerance, in
    /// centipawns, makes bad moves more likely.
    Careless {
        depth: u32,
        tolerance: f64,
    },
    /// Stockfish limits itself to the Elo of the level.
    Limited,
    Full,
}

impl Level {
    /// Careless levels think for a fixed depth and cannot plan their time.
    pub fn can_use_a_clock(&self) -> bool {
        !matches!(self.style, Style::Careless { .. })
    }
}

const fn careless(id: u8, name: &'static str, depth: u32, tolerance: f64) -> Level {
    Level { id, name, elo: None, style: Style::Careless { depth, tolerance } }
}

const fn limited(id: u8, name: &'static str, elo: u16) -> Level {
    Level { id, name, elo: Some(elo), style: Style::Limited }
}

pub const LEVELS: [Level; 12] = [
    careless(1, "First steps", 1, 320.0),
    careless(2, "Beginner", 2, 160.0),
    careless(3, "Casual", 4, 70.0),
    limited(4, "Club beginner", 1350),
    limited(5, "Club player", 1500),
    limited(6, "Strong club player", 1700),
    limited(7, "Tournament player", 1900),
    limited(8, "Expert", 2100),
    limited(9, "Master", 2300),
    limited(10, "Grandmaster", 2550),
    limited(11, "World champion", 2850),
    Level { id: 12, name: "Full Stockfish", elo: None, style: Style::Full },
];

/// How well a move was played.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Judgement {
    pub verdict: Verdict,
    pub best: String,
    pub best_san: String,
    pub best_line: Vec<String>,
    /// The chances of the player who moved, from 0 to 100, with the best move and
    /// with the move that was played.
    pub chances_before: f64,
    pub chances_after: f64,
}

type Seat = Mutex<Option<Engine>>;

pub struct Coach {
    engine: PathBuf,
    questions: watch::Sender<Option<AdviceRequest>>,
    opponent: Seat,
    judge: Seat,
}

impl Coach {
    /// Must be called from within a Tokio runtime. No engine starts before it is needed.
    pub fn new(
        engine: PathBuf,
        on_advice: impl Fn(AdviceEvent) + Send + Sync + 'static,
    ) -> Self {
        let (questions, inbox) = watch::channel(None);
        tokio::spawn(advise(engine.clone(), inbox, on_advice));
        Self { engine, questions, opponent: Seat::default(), judge: Seat::default() }
    }

    /// Starts thinking about a position. A newer question replaces an older one.
    pub fn ask(&self, question: AdviceRequest) {
        self.questions.send_replace(Some(question));
    }

    pub fn stop(&self) {
        self.questions.send_replace(None);
    }

    /// The reply of an opponent of the given level.
    pub async fn reply(&self, line: &Line, level: u8) -> Result<Move> {
        let level = LEVELS
            .iter()
            .find(|candidate| candidate.id == level)
            .ok_or_else(|| Error::NotFound("This level does not exist.".into()))?;
        let mut seat = self.opponent.lock().await;
        let engine = seated(&mut seat, &self.engine).await?;
        let answer = play(engine, line, level).await;
        vacate_on_failure(&mut seat, &answer);
        answer
    }

    /// Compares a move with the best one. `line` ends just before the move.
    pub async fn judge(&self, line: &Line, played: Move) -> Result<Judgement> {
        let mut seat = self.judge.lock().await;
        let engine = seated(&mut seat, &self.engine).await?;
        let judgement = compare(engine, line, played).await;
        vacate_on_failure(&mut seat, &judgement);
        judgement
    }

    /// Clears what the opponent remembers of the last game.
    pub async fn new_game(&self) -> Result<()> {
        match self.opponent.lock().await.as_mut() {
            Some(engine) => engine.new_game().await,
            None => Ok(()),
        }
    }
}

/// Starts the engine for a role unless it is already running.
async fn seated<'a>(seat: &'a mut Option<Engine>, path: &Path) -> Result<&'a mut Engine> {
    if seat.is_none() {
        *seat = Some(Engine::start(path).await?);
    }
    Ok(seat.as_mut().expect("the engine was just started"))
}

/// An engine that failed is not used again. The next question starts a new one.
fn vacate_on_failure<T>(seat: &mut Option<Engine>, result: &Result<T>) {
    if matches!(result, Err(Error::Engine(_))) {
        *seat = None;
    }
}

async fn play(engine: &mut Engine, line: &Line, level: &Level) -> Result<Move> {
    match level.style {
        Style::Careless { depth, tolerance } => {
            engine.set_option("UCI_LimitStrength", false).await?;
            engine.set_option("MultiPV", 24).await?;
            let limit = Limit::DepthOrMillis(depth, 1_000);
            let answer = engine.search(line, limit).await?;
            let board = line.last();
            let choice = pick(&answer.thoughts.candidates, board.side_to_move(), tolerance);
            match choice.and_then(|choice| choice.moves.first()) {
                Some(uci) => position::parse_uci(&board, uci),
                None => Ok(answer.best),
            }
        }
        Style::Limited | Style::Full => {
            engine.set_option("MultiPV", 1).await?;
            if let Some(elo) = level.elo {
                engine.set_option("UCI_Elo", elo).await?;
            }
            engine.set_option("UCI_LimitStrength", level.elo.is_some()).await?;
            Ok(engine.search(line, Limit::Millis(700)).await?.best)
        }
    }
}

/// Picks a move at random. The more a move gives away, the less likely it is.
fn pick(candidates: &[Candidate], mover: Color, tolerance: f64) -> Option<&Candidate> {
    let value = |candidate: &Candidate| {
        let white = match candidate.score {
            Score::Cp(value) => f64::from(value.clamp(-2_000, 2_000)),
            Score::Mate(moves) => f64::from(moves.signum() * 3_000),
        };
        if mover == Color::White { white } else { -white }
    };
    let best = candidates.iter().map(value).fold(f64::NEG_INFINITY, f64::max);
    let weight = |candidate: &Candidate| ((value(candidate) - best) / tolerance).exp();
    let total: f64 = candidates.iter().map(weight).sum();
    let mut ticket = rand::rng().random_range(0.0..1.0) * total;
    candidates
        .iter()
        .find(|candidate| {
            ticket -= weight(candidate);
            ticket <= 0.0
        })
        .or(candidates.first())
}

async fn compare(engine: &mut Engine, line: &Line, played: Move) -> Result<Judgement> {
    let board = line.last();
    if !board.is_legal(played) {
        return Err(Error::IllegalMove(played.to_string()));
    }
    let mover = board.side_to_move();
    let before = engine.search(line, JUDGE_LIMIT).await?;
    let best = before
        .thoughts
        .candidates
        .first()
        .ok_or_else(|| Error::Engine("it gave no score".into()))?;
    let chances_before = best.score.chances(mover);

    let mut after = line.clone();
    after.moves.push(played);
    let chances_after = if played == before.best {
        chances_before
    } else {
        match crate::review::final_chances(&after.last()) {
            Some(white) => crate::score::for_color(white, mover),
            None => {
                let answer = engine.search(&after, JUDGE_LIMIT).await?;
                let reply = answer.thoughts.candidates.first();
                reply.map_or(chances_before, |reply| reply.score.chances(mover))
            }
        }
    };
    Ok(Judgement {
        verdict: Verdict::new(played == before.best, chances_before, chances_after),
        best: position::uci(&board, before.best),
        best_san: position::san(&board, before.best),
        best_line: position::san_line(&board, &best.moves),
        chances_before,
        // A deeper look can find that the played move was even better than expected.
        chances_after,
    })
}

/// Answers questions one after another until the coach is dropped.
async fn advise(
    path: PathBuf,
    mut inbox: watch::Receiver<Option<AdviceRequest>>,
    on_advice: impl Fn(AdviceEvent) + Send + Sync + 'static,
) {
    let mut seat = None;
    loop {
        let question = inbox.borrow_and_update().clone();
        if let Some(question) = question {
            let id = question.id;
            let result = answer(&mut seat, &path, question, &mut inbox, &on_advice).await;
            vacate_on_failure(&mut seat, &result);
            if let Err(error) = result {
                on_advice(AdviceEvent::Failed { id, message: error.to_string() });
            }
        }
        if inbox.changed().await.is_err() {
            return;
        }
    }
}

async fn answer(
    seat: &mut Option<Engine>,
    path: &Path,
    question: AdviceRequest,
    inbox: &mut watch::Receiver<Option<AdviceRequest>>,
    on_advice: &(impl Fn(AdviceEvent) + Send + Sync + 'static),
) -> Result<()> {
    let line = Line::parse(&question.start_fen, &question.moves)?;
    let board = line.last();
    let threads = std::thread::available_parallelism().map_or(2, usize::from);
    let engine = seated(seat, path).await?;
    // Leaves room for the opponent, the judge and the interface.
    engine.set_option("Threads", (threads / 2).clamp(1, 8)).await?;
    engine.set_option("Hash", 256).await?;
    engine.set_option("MultiPV", question.choices.clamp(1, 5)).await?;

    let send = |thoughts: &Thoughts, finished| {
        on_advice(AdviceEvent::Advice(Advice {
            id: question.id,
            depth: thoughts.depth,
            nodes_per_second: thoughts.nodes_per_second,
            choices: thoughts
                .candidates
                .iter()
                .map(|candidate| Choice {
                    score: candidate.score,
                    moves: candidate.moves.clone(),
                    san: position::san_line(&board, &candidate.moves),
                })
                .collect(),
            finished,
        }));
    };

    // The first rounds of thought take almost no time. Only the latest one is worth
    // sending, but it must not be held back until the next round is complete.
    let (rounds, mut latest) = watch::channel(Thoughts::default());
    let search = engine.search_until(
        &line,
        ADVICE_LIMIT,
        |thoughts| {
            rounds.send_replace(thoughts.clone());
        },
        async {
            // An error means that the coach is gone, which ends the search as well.
            let _ = inbox.changed().await;
            // Leaves the new question for `advise` to pick up.
            inbox.mark_changed();
        },
    );
    let forward = async {
        loop {
            if latest.changed().await.is_err() {
                return;
            }
            let thoughts = latest.borrow_and_update().clone();
            send(&thoughts, false);
            sleep_until(Instant::now() + ADVICE_INTERVAL).await;
        }
    };
    let answer = tokio::select! {
        answer = search => answer?,
        () = forward => unreachable!("the search keeps the channel open"),
    };
    if !answer.thoughts.candidates.is_empty() {
        send(&answer.thoughts, true);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(uci: &str, score: Score) -> Candidate {
        Candidate { score, moves: vec![uci.into()] }
    }

    #[test]
    fn levels_are_numbered_in_order_and_grow_in_strength() {
        assert!(LEVELS.iter().enumerate().all(|(index, level)| {
            usize::from(level.id) == index + 1 && !level.name.is_empty()
        }));
        let limits: Vec<_> = LEVELS.iter().filter_map(|level| level.elo).collect();
        assert!(limits.is_sorted());
        assert!(limits.iter().all(|elo| (1320..=3190).contains(elo)));
    }

    #[test]
    fn a_careless_opponent_avoids_moves_that_lose_everything() {
        let candidates = [
            candidate("a2a3", Score::Cp(20)),
            candidate("b2b3", Score::Cp(0)),
            candidate("c2c3", Score::Mate(-1)),
        ];
        let picks: Vec<_> = (0..2_000)
            .map(|_| pick(&candidates, Color::White, 70.0).unwrap().moves[0].as_str())
            .collect();
        let count = |uci| picks.iter().filter(|pick| **pick == uci).count();
        assert!(count("a2a3") > count("b2b3"));
        assert!(count("b2b3") > 200);
        assert_eq!(count("c2c3"), 0);
    }

    #[test]
    fn picking_works_for_black_and_without_candidates() {
        let candidates =
            [candidate("a7a6", Score::Cp(-900)), candidate("b7b6", Score::Cp(900))];
        assert!((0..500).all(|_| {
            pick(&candidates, Color::Black, 70.0).unwrap().moves[0] == "a7a6"
        }));
        assert_eq!(pick(&[], Color::White, 70.0), None);
    }
}
