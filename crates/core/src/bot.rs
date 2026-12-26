//! Lets Stockfish play on Lichess through the official Bot API.
//!
//! Lichess allows engines only on accounts that everybody can recognise as bots. So does
//! this module: it checks the account first and refuses all others.
//! See <https://lichess.org/api#tag/bot>.

use std::path::Path;
use std::time::Duration;

use cozy_chess::Color;
use futures_util::StreamExt;
use futures_util::future::BoxFuture;
use futures_util::stream::FuturesUnordered;
use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tokio::time::{sleep, timeout};
use ts_rs::TS;

use crate::coach::Level;
use crate::engine::{Engine, Limit};
use crate::lines::Lines;
use crate::position::{self, Line, START_FEN, Side};
use crate::score::Score;
use crate::{Error, Result};

/// The title that Lichess gives to bot accounts.
const BOT: &str = "BOT";
/// Lichess sends an empty line every seven seconds. A longer silence means that the
/// connection is dead.
const SILENCE: Duration = Duration::from_secs(25);
const FIRST_PAUSE: Duration = Duration::from_secs(2);
const LONGEST_PAUSE: Duration = Duration::from_secs(120);
/// Lichess asks for a full minute after too many requests.
const RATE_LIMIT_PAUSE: Duration = Duration::from_secs(65);
/// Half an hour for each player.
const LONGEST_CLOCK: u32 = 30 * 60;

/// Which challenges to accept and how strong to play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BotRules {
    pub level: u8,
    /// Also accept games that count for the rating of the bot.
    pub rated: bool,
    /// Also accept challenges from people. They see that they play against a bot.
    pub people: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BotGame {
    pub id: String,
    pub url: String,
    pub side: Side,
    pub opponent: String,
    pub opponent_rating: Option<u16>,
    pub opponent_is_bot: bool,
    pub start_fen: String,
    pub moves: Vec<String>,
    pub white_millis: u32,
    pub black_millis: u32,
    /// What the engine thought when it made its last move.
    pub score: Option<Score>,
    /// Missing while the game goes on. Otherwise the word Lichess uses, such as `mate`.
    pub ended: Option<String>,
    pub winner: Option<Side>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum BotEvent {
    /// Connected and ready for challenges.
    Waiting,
    Challenge {
        from: String,
        accepted: bool,
    },
    /// The opponent did not want to play.
    Declined {
        by: String,
    },
    Game(BotGame),
    /// A game could not be continued.
    Trouble {
        message: String,
    },
    Reconnecting {
        seconds: u32,
    },
    Stopped {
        message: Option<String>,
    },
}

#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct OnlineBot {
    pub name: String,
    pub blitz: Option<u16>,
    pub rapid: Option<u16>,
}

pub struct Bot {
    client: Client,
    address: String,
    token: String,
    id: String,
    pub name: String,
}

#[derive(Deserialize)]
struct Account {
    id: String,
    username: String,
    title: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Incoming {
    Challenge {
        challenge: Challenge,
    },
    ChallengeDeclined {
        challenge: Challenge,
    },
    GameStart {
        game: GameId,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
struct GameId {
    #[serde(rename = "gameId")]
    id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Challenge {
    id: String,
    challenger: Player,
    dest_user: Option<Player>,
    variant: Variant,
    rated: bool,
    speed: String,
    time_control: TimeControl,
}

#[derive(Debug, Deserialize)]
struct Variant {
    key: String,
}

#[derive(Debug, Deserialize)]
struct TimeControl {
    #[serde(rename = "type")]
    kind: String,
    limit: Option<u32>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Player {
    id: String,
    name: String,
    title: Option<String>,
    rating: Option<u16>,
    ai_level: Option<u8>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum GameUpdate {
    GameFull(Box<GameFull>),
    GameState(GameState),
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GameFull {
    white: Player,
    black: Player,
    initial_fen: String,
    state: GameState,
}

#[derive(Debug, Deserialize)]
struct GameState {
    moves: String,
    wtime: u64,
    btime: u64,
    winc: u64,
    binc: u64,
    status: String,
    winner: Option<Side>,
}

impl Bot {
    /// Signs in with an access token that has the permission `bot:play`.
    pub async fn sign_in(client: Client, address: &str, token: &str) -> Result<Self> {
        let request = client.get(format!("{address}/api/account")).bearer_auth(token);
        let account: Account = expect_success(request.send().await?).await?.json().await?;
        if account.title.as_deref() != Some(BOT) {
            return Err(Error::Refused(format!(
                "{} is not a bot account. Engines may only play on accounts that Lichess \
                 marks as BOT.",
                account.username
            )));
        }
        Ok(Self {
            client,
            address: address.to_owned(),
            token: token.to_owned(),
            id: account.id,
            name: account.username,
        })
    }

    fn get(&self, path: &str) -> RequestBuilder {
        self.client.get(format!("{}{path}", self.address)).bearer_auth(&self.token)
    }

    async fn post(&self, path: &str, form: &[(&str, String)]) -> Result<()> {
        let request = self.client.post(format!("{}{path}", self.address));
        let response = request.bearer_auth(&self.token).form(form).send().await?;
        expect_success(response).await.map(drop)
    }

    async fn stream(&self, path: &str) -> Result<Lines> {
        Ok(Lines::new(expect_success(self.get(path).send().await?).await?))
    }

    pub async fn online_bots(&self) -> Result<Vec<OnlineBot>> {
        #[derive(Deserialize)]
        struct User {
            id: String,
            username: String,
            #[serde(default)]
            perfs: Perfs,
        }
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Perfs {
            blitz: Option<Perf>,
            rapid: Option<Perf>,
        }
        #[derive(Deserialize)]
        struct Perf {
            rating: u16,
        }
        let mut lines = self.stream("/api/bot/online?nb=100").await?;
        let mut bots = Vec::new();
        while let Some(line) = lines.next().await? {
            if line.is_empty() {
                continue;
            }
            let user: User = serde_json::from_slice(&line)?;
            if user.id != self.id {
                bots.push(OnlineBot {
                    name: user.username,
                    blitz: user.perfs.blitz.map(|perf| perf.rating),
                    rapid: user.perfs.rapid.map(|perf| perf.rating),
                });
            }
        }
        Ok(bots)
    }

    /// Invites another bot to a game. Lichess reports the answer as an event.
    pub async fn challenge(
        &self,
        opponent: &str,
        minutes: u32,
        increment: u32,
        rated: bool,
    ) -> Result<()> {
        let allowed =
            |char: char| char.is_ascii_alphanumeric() || matches!(char, '_' | '-');
        if opponent.is_empty() || !opponent.chars().all(allowed) {
            return Err(Error::NotFound(format!("\"{opponent}\" is not a user name.")));
        }
        self.post(
            &format!("/api/challenge/{opponent}"),
            &[
                ("clock.limit", (minutes * 60).to_string()),
                ("clock.increment", increment.to_string()),
                ("rated", rated.to_string()),
                ("variant", "standard".into()),
            ],
        )
        .await
    }

    /// Accepts challenges and plays, one game at a time, until `stop` becomes true. A
    /// game that is running by then is finished first.
    pub async fn run(
        &self,
        engine: &Path,
        level: &Level,
        rules: BotRules,
        mut stop: watch::Receiver<bool>,
        report: &(impl Fn(BotEvent) + Sync),
    ) {
        let mut games: FuturesUnordered<BoxFuture<(String, Result<()>)>> =
            FuturesUnordered::new();
        let mut running: Vec<String> = Vec::new();
        let mut pause = FIRST_PAUSE;
        loop {
            let connected = async {
                let mut events = self.stream("/api/stream/event").await?;
                report(BotEvent::Waiting);
                pause = FIRST_PAUSE;
                loop {
                    let line = tokio::select! {
                        line = timeout(SILENCE, events.next()) => line,
                        Some((id, result)) = games.next(), if !games.is_empty() => {
                            finish(&mut running, &id, result, report);
                            continue;
                        }
                        _ = stop.wait_for(|stop| *stop) => return Ok(()),
                    };
                    let Ok(Some(line)) = line.map_err(|_| dropped())? else {
                        return Err(dropped());
                    };
                    if line.is_empty() {
                        continue;
                    }
                    match serde_json::from_slice(&line)? {
                        Incoming::Challenge { challenge } => {
                            self.answer(&challenge, rules, !games.is_empty(), report)
                                .await?;
                        }
                        Incoming::ChallengeDeclined { challenge } => {
                            let by = challenge.dest_user.unwrap_or_default().name;
                            report(BotEvent::Declined { by });
                        }
                        // After a reconnection, Lichess announces running games again.
                        Incoming::GameStart { game } if !running.contains(&game.id) => {
                            running.push(game.id.clone());
                            games.push(Box::pin(async move {
                                let result =
                                    self.play(&game.id, engine, level, report).await;
                                (game.id, result)
                            }));
                        }
                        Incoming::GameStart { .. } | Incoming::Other => {}
                    }
                }
            };
            let result: Result<()> = connected.await;
            let message = match result {
                Ok(()) => None,
                // Trying again would not help.
                Err(error @ Error::Refused(_)) => Some(error.to_string()),
                Err(error) => {
                    if matches!(error, Error::Online(_)) && error.to_string() == TOO_MANY {
                        pause = RATE_LIMIT_PAUSE;
                    }
                    report(BotEvent::Reconnecting { seconds: pause.as_secs() as u32 });
                    let waiting = sleep(pause);
                    tokio::pin!(waiting);
                    let stopped = loop {
                        tokio::select! {
                            () = &mut waiting => break false,
                            Some((id, result)) = games.next(), if !games.is_empty() => {
                                finish(&mut running, &id, result, report);
                            }
                            _ = stop.wait_for(|stop| *stop) => break true,
                        }
                    };
                    pause = (pause * 2).min(LONGEST_PAUSE);
                    if !stopped {
                        continue;
                    }
                    None
                }
            };
            while let Some((id, result)) = games.next().await {
                finish(&mut running, &id, result, report);
            }
            report(BotEvent::Stopped { message });
            return;
        }
    }

    async fn answer(
        &self,
        challenge: &Challenge,
        rules: BotRules,
        busy: bool,
        report: &impl Fn(BotEvent),
    ) -> Result<()> {
        if challenge.challenger.id == self.id {
            return Ok(());
        }
        let refusal = refusal(challenge, rules, busy);
        let (action, form) = match refusal {
            None => ("accept", vec![]),
            Some(reason) => ("decline", vec![("reason", reason.to_owned())]),
        };
        let path = format!("/api/challenge/{}/{action}", challenge.id);
        match self.post(&path, &form).await {
            Ok(()) => report(BotEvent::Challenge {
                from: challenge.challenger.name.clone(),
                accepted: refusal.is_none(),
            }),
            // The challenge was withdrawn in the meantime.
            Err(Error::NotFound(_)) => {}
            Err(error) => return Err(error),
        }
        Ok(())
    }

    /// Plays one game to its end and survives lost connections on the way.
    async fn play(
        &self,
        id: &str,
        engine: &Path,
        level: &Level,
        report: &impl Fn(BotEvent),
    ) -> Result<()> {
        let mut engine = Engine::start(engine).await?;
        let threads = std::thread::available_parallelism().map_or(2, usize::from);
        engine.set_option("Threads", (threads / 2).clamp(1, 8)).await?;
        engine.set_option("Hash", 128).await?;
        // Time that is lost on the way to Lichess and back.
        engine.set_option("Move Overhead", 400).await?;
        if let Some(elo) = level.elo {
            engine.set_option("UCI_Elo", elo).await?;
        }
        engine.set_option("UCI_LimitStrength", level.elo.is_some()).await?;

        let mut pause = FIRST_PAUSE;
        loop {
            match self.follow(id, &mut engine, report).await {
                Ok(()) => return Ok(()),
                Err(Error::Online(_)) => {
                    sleep(pause).await;
                    pause = (pause * 2).min(LONGEST_PAUSE);
                }
                Err(error) => return Err(error),
            }
        }
    }

    /// Follows a game until it ends or the connection is lost.
    async fn follow(
        &self,
        id: &str,
        engine: &mut Engine,
        report: &impl Fn(BotEvent),
    ) -> Result<()> {
        let mut updates = self.stream(&format!("/api/bot/game/stream/{id}")).await?;
        let mut game: Option<BotGame> = None;
        loop {
            let line = timeout(SILENCE, updates.next()).await.map_err(|_| dropped())??;
            let Some(line) = line else { return Err(dropped()) };
            if line.is_empty() {
                continue;
            }
            let state = match serde_json::from_slice(&line)? {
                GameUpdate::GameFull(full) => {
                    game = Some(self.describe(id, &full));
                    full.state
                }
                GameUpdate::GameState(state) => state,
                GameUpdate::Other => continue,
            };
            let Some(game) = &mut game else { continue };
            let raw: Vec<_> = state.moves.split_ascii_whitespace().collect();
            let line = Line::parse(&game.start_fen, &raw)?;
            game.moves = standard_moves(&line);
            game.white_millis = u32::try_from(state.wtime).unwrap_or(u32::MAX);
            game.black_millis = u32::try_from(state.btime).unwrap_or(u32::MAX);
            if !matches!(state.status.as_str(), "created" | "started") {
                game.ended = Some(state.status);
                game.winner = state.winner;
                report(BotEvent::Game(game.clone()));
                return Ok(());
            }
            report(BotEvent::Game(game.clone()));

            let board = line.last();
            if board.side_to_move() != Color::from(game.side)
                || position::legal_move_count(&board) == 0
            {
                continue;
            }
            let answer = engine
                .search(
                    &line,
                    Limit::Clock {
                        white: state.wtime,
                        black: state.btime,
                        white_increment: state.winc,
                        black_increment: state.binc,
                    },
                )
                .await?;
            game.score = answer.thoughts.candidates.first().map(|best| best.score);
            let mv = position::uci(&board, answer.best);
            match self.post(&format!("/api/bot/game/{id}/move/{mv}"), &[]).await {
                // The game ended while the engine was thinking. The next line says how.
                Ok(()) | Err(Error::NotFound(_)) => {}
                Err(error) => return Err(error),
            }
        }
    }

    fn describe(&self, id: &str, full: &GameFull) -> BotGame {
        let (side, opponent) = if full.white.id == self.id {
            (Side::White, &full.black)
        } else {
            (Side::Black, &full.white)
        };
        BotGame {
            id: id.to_owned(),
            url: format!("https://lichess.org/{id}"),
            side,
            opponent: match opponent.ai_level {
                Some(level) => format!("Stockfish level {level}"),
                None => opponent.name.clone(),
            },
            opponent_rating: opponent.rating,
            opponent_is_bot: opponent.title.as_deref() == Some(BOT)
                || opponent.ai_level.is_some(),
            start_fen: if full.initial_fen == "startpos" {
                START_FEN.into()
            } else {
                full.initial_fen.clone()
            },
            moves: Vec::new(),
            white_millis: 0,
            black_millis: 0,
            score: None,
            ended: None,
            winner: None,
        }
    }
}

fn finish(
    running: &mut Vec<String>,
    id: &str,
    result: Result<()>,
    report: &impl Fn(BotEvent),
) {
    running.retain(|other| other != id);
    if let Err(error) = result {
        report(BotEvent::Trouble { message: error.to_string() });
    }
}

/// The reason to decline a challenge, in the words that Lichess expects.
fn refusal(challenge: &Challenge, rules: BotRules, busy: bool) -> Option<&'static str> {
    let clock = challenge.time_control.limit;
    if busy {
        Some("later")
    } else if challenge.variant.key != "standard" {
        Some("standard")
    } else if challenge.time_control.kind != "clock" {
        Some("timeControl")
    } else if challenge.speed == "ultraBullet" {
        Some("tooFast")
    } else if clock.is_none_or(|limit| limit > LONGEST_CLOCK) {
        Some("tooSlow")
    } else if challenge.rated && !rules.rated {
        Some("casual")
    } else if challenge.challenger.title.as_deref() != Some(BOT) && !rules.people {
        Some("onlyBot")
    } else {
        None
    }
}

/// Lichess writes castling as king to rook. The rest of Movelight does not.
fn standard_moves(line: &Line) -> Vec<String> {
    let mut board = line.start.clone();
    line.moves
        .iter()
        .map(|&mv| {
            let text = position::uci(&board, mv);
            board.play_unchecked(mv);
            text
        })
        .collect()
}

const TOO_MANY: &str = "Lichess asks for a pause. Wait a minute and try again.";

fn dropped() -> Error {
    Error::Online("The connection to Lichess was lost.".into())
}

async fn expect_success(response: Response) -> Result<Response> {
    match response.status() {
        status if status.is_success() => Ok(response),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(Error::Refused(
            "Lichess does not accept this token. It needs the permission \"Play games with \
             the bot API\"."
                .into(),
        )),
        StatusCode::TOO_MANY_REQUESTS => Err(Error::Online(TOO_MANY.into())),
        // Lichess explains in `error` why a move or a challenge was not possible.
        StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND => {
            #[derive(Deserialize)]
            struct Problem {
                error: String,
            }
            let problem = response.json::<Problem>().await.ok();
            Err(Error::NotFound(
                problem.map_or("Lichess did not accept this.".into(), |one| one.error),
            ))
        }
        status => Err(Error::Online(format!("Lichess answered with an error ({status})."))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: BotRules = BotRules { level: 12, rated: true, people: true };

    fn challenge(change: impl Fn(&mut serde_json::Value)) -> Challenge {
        let mut json = serde_json::json!({
            "id": "H9fIRZUk", "status": "created", "rated": true, "speed": "rapid",
            "challenger": {"id": "rival", "name": "Rival", "rating": 1500, "title": null},
            "destUser": {"id": "bot0", "name": "Bot0", "title": "BOT", "online": true},
            "variant": {"key": "standard", "name": "Standard", "short": "Std"},
            "timeControl": {"type": "clock", "limit": 600, "increment": 0, "show": "10+0"},
        });
        change(&mut json);
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn ordinary_challenges_are_accepted() {
        assert_eq!(refusal(&challenge(|_| {}), ALL, false), None);
    }

    #[test]
    fn everything_else_is_declined_with_the_right_reason() {
        let same = |_: &mut serde_json::Value| {};
        let rules = |rated, people| BotRules { rated, people, ..ALL };
        assert_eq!(refusal(&challenge(same), ALL, true), Some("later"));
        assert_eq!(refusal(&challenge(same), rules(false, true), false), Some("casual"));
        assert_eq!(refusal(&challenge(same), rules(true, false), false), Some("onlyBot"));
        let bot = challenge(|json| json["challenger"]["title"] = "BOT".into());
        assert_eq!(refusal(&bot, rules(true, false), false), None);
        let variant = challenge(|json| json["variant"]["key"] = "atomic".into());
        assert_eq!(refusal(&variant, ALL, false), Some("standard"));
        let fast = challenge(|json| json["speed"] = "ultraBullet".into());
        assert_eq!(refusal(&fast, ALL, false), Some("tooFast"));
        let slow = challenge(|json| json["timeControl"]["limit"] = 10_800.into());
        assert_eq!(refusal(&slow, ALL, false), Some("tooSlow"));
        let days = challenge(|json| {
            json["timeControl"] =
                serde_json::json!({"type": "correspondence", "daysPerTurn": 2});
        });
        assert_eq!(refusal(&days, ALL, false), Some("timeControl"));
    }

    #[test]
    fn unknown_messages_are_ignored() {
        for line in [r#"{"type":"challengeCanceled","challenge":{}}"#, r#"{"type":"new"}"#]
        {
            assert!(matches!(serde_json::from_str(line).unwrap(), Incoming::Other));
        }
        let chat = r#"{"type":"chatLine","username":"x","text":"hi","room":"player"}"#;
        assert!(matches!(serde_json::from_str(chat).unwrap(), GameUpdate::Other));
    }

    #[test]
    fn castling_is_translated() {
        let line = Line::parse(
            START_FEN,
            &["g1f3", "g8f6", "g2g3", "g7g6", "f1g2", "f8g7", "e1h1"],
        )
        .unwrap();
        assert_eq!(standard_moves(&line).last().unwrap(), "e1g1");
    }
}
