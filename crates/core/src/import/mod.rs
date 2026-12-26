//! Fetches the player's finished games from the chess sites, through the public
//! interfaces that the sites offer for this. Games in progress are never requested.

mod chesscom;
mod lichess;

use std::time::Duration;

use cozy_chess::Move;
use reqwest::{Client, Response, StatusCode};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::position::Side;
use crate::{Error, Result};

const USER_AGENT: &str = "chess-trainer-desktop/1.0";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Site {
    Lichess,
    Chesscom,
}

/// The result from the player's point of view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum GameResult {
    Win,
    Draw,
    Loss,
}

/// How a game ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Finish {
    Checkmate,
    Resignation,
    Time,
    Abandoned,
    Stalemate,
    Repetition,
    Agreement,
    Material,
    FiftyMoves,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Speed {
    Bullet,
    Blitz,
    Rapid,
    Classical,
    Correspondence,
}

#[derive(Clone, Debug)]
pub struct ImportedGame {
    pub site: Site,
    pub site_id: String,
    pub url: String,
    /// In seconds since 1970.
    pub played_at: i64,
    pub player: String,
    pub side: Side,
    pub opponent: String,
    pub rating: Option<u16>,
    pub opponent_rating: Option<u16>,
    pub result: GameResult,
    pub finish: Finish,
    pub speed: Speed,
    pub moves: Vec<Move>,
}

/// Where the sites can be reached. Tests use a server of their own.
#[derive(Clone, Debug)]
pub struct Addresses {
    pub lichess: String,
    pub chesscom: String,
}

impl Default for Addresses {
    fn default() -> Self {
        Self {
            lichess: "https://lichess.org".into(),
            chesscom: "https://api.chess.com".into(),
        }
    }
}

/// What to fetch.
#[derive(Clone, Debug)]
pub struct Order {
    pub site: Site,
    pub player: String,
    /// Fetch at most this many games, the newest ones.
    pub limit: usize,
    /// Leave out games that ended at or before this moment.
    pub after: Option<i64>,
}

pub fn client() -> Client {
    Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(15))
        // The time between two pieces of an answer, not the time for all of it.
        .read_timeout(Duration::from_secs(30))
        .build()
        .expect("the settings of the client are valid")
}

/// Hands each game to `take` as soon as it has arrived.
pub async fn import(
    client: &Client,
    addresses: &Addresses,
    order: &Order,
    take: impl FnMut(ImportedGame) -> Result<()>,
) -> Result<()> {
    // The name becomes part of an address.
    let allowed = |char: char| char.is_ascii_alphanumeric() || matches!(char, '_' | '-');
    if !(2..=30).contains(&order.player.len()) || !order.player.chars().all(allowed) {
        return Err(Error::NotFound(format!("\"{}\" is not a user name.", order.player)));
    }
    match order.site {
        Site::Lichess => lichess::import(client, &addresses.lichess, order, take).await,
        Site::Chesscom => chesscom::import(client, &addresses.chesscom, order, take).await,
    }
}

/// Turns the answers that every site gives in the same way into messages.
fn check(response: Response, site: &str, player: &str) -> Result<Response> {
    match response.status() {
        status if status.is_success() => Ok(response),
        StatusCode::NOT_FOUND | StatusCode::GONE => {
            Err(Error::NotFound(format!("{site} has no player called {player}.")))
        }
        StatusCode::TOO_MANY_REQUESTS => Err(Error::Online(format!(
            "{site} asks for a pause. Wait a minute and try again."
        ))),
        status => Err(Error::Online(format!("{site} answered with an error ({status})."))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn names_that_could_change_the_address_are_refused() {
        for player in ["", "a", "../admin", "name?x=1", "a b", &"x".repeat(31)] {
            let order =
                Order { site: Site::Lichess, player: player.into(), limit: 1, after: None };
            let result = import(&client(), &Addresses::default(), &order, |_| Ok(())).await;
            assert!(matches!(result, Err(Error::NotFound(_))), "{player}");
        }
    }
}
