//! `GET /pub/player/{name}/games/archives`: one address for each month with games.
//! See <https://www.chess.com/news/view/published-data-api>.

use reqwest::Client;
use serde::Deserialize;

use super::{Finish, GameResult, ImportedGame, Order, Site, Speed, check};
use crate::pgn;
use crate::position::{START_FEN, Side};
use crate::{Error, Result};

#[derive(Deserialize)]
struct Archives {
    archives: Vec<String>,
}

#[derive(Deserialize)]
struct Month {
    games: Vec<Game>,
}

#[derive(Deserialize)]
struct Game {
    url: String,
    uuid: String,
    #[serde(default)]
    pgn: String,
    end_time: i64,
    time_class: String,
    rules: String,
    #[serde(default)]
    initial_setup: String,
    white: Player,
    black: Player,
}

#[derive(Deserialize)]
struct Player {
    username: String,
    rating: Option<u16>,
    result: String,
}

pub async fn import(
    client: &Client,
    address: &str,
    order: &Order,
    mut take: impl FnMut(ImportedGame) -> Result<()>,
) -> Result<()> {
    let player = order.player.to_lowercase();
    let archives: Archives = check(
        client.get(format!("{address}/pub/player/{player}/games/archives")).send().await?,
        "Chess.com",
        &order.player,
    )?
    .json()
    .await?;

    let mut taken = 0;
    // Months come oldest first and are fetched one at a time, as Chess.com asks.
    for month in archives.archives.iter().rev() {
        let (Some(year), Some(month)) = month_of(month) else {
            return Err(Error::Online(
                "Chess.com sent an unexpected list of games.".into(),
            ));
        };
        let month: Month = check(
            client
                .get(format!("{address}/pub/player/{player}/games/{year}/{month}"))
                .send()
                .await?,
            "Chess.com",
            &order.player,
        )?
        .json()
        .await?;
        for game in month.games.into_iter().rev() {
            if order.after.is_some_and(|after| game.end_time <= after) {
                return Ok(());
            }
            if let Some(game) = read(&game, &player)? {
                take(game)?;
                taken += 1;
                if taken == order.limit {
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

/// Takes the year and the month from the end of an archive address. The rest of the
/// address is not used, so an answer cannot send the application anywhere else.
fn month_of(archive: &str) -> (Option<u16>, Option<String>) {
    let mut parts = archive.rsplit('/');
    let month = parts.next().and_then(|part| part.parse::<u8>().ok());
    let year = parts.next().and_then(|part| part.parse().ok());
    (
        year,
        month.filter(|month| (1..=12).contains(month)).map(|month| format!("{month:02}")),
    )
}

/// Returns nothing for other kinds of chess and for games without moves.
fn read(game: &Game, player: &str) -> Result<Option<ImportedGame>> {
    let standard_start = game.initial_setup.is_empty() || game.initial_setup == START_FEN;
    if game.rules != "chess" || !standard_start || game.pgn.is_empty() {
        return Ok(None);
    }
    let (side, own, other) = if game.white.username.eq_ignore_ascii_case(player) {
        (Side::White, &game.white, &game.black)
    } else {
        (Side::Black, &game.black, &game.white)
    };
    let result = match (own.result.as_str(), other.result.as_str()) {
        ("win", _) => GameResult::Win,
        (_, "win") => GameResult::Loss,
        _ => GameResult::Draw,
    };
    // The loser's entry says how the game was lost. In a draw both say the same.
    let reason = if result == GameResult::Win { &other.result } else { &own.result };
    let finish = match reason.as_str() {
        "checkmated" => Finish::Checkmate,
        "resigned" => Finish::Resignation,
        "timeout" => Finish::Time,
        "abandoned" => Finish::Abandoned,
        "stalemate" => Finish::Stalemate,
        "repetition" => Finish::Repetition,
        "agreed" => Finish::Agreement,
        "insufficient" | "timevsinsufficient" => Finish::Material,
        "50move" => Finish::FiftyMoves,
        _ => Finish::Other,
    };
    let moves = pgn::Game::parse(&game.pgn).map(|game| game.play()).transpose()?;
    Ok(Some(ImportedGame {
        site: Site::Chesscom,
        site_id: game.uuid.clone(),
        url: game.url.clone(),
        played_at: game.end_time,
        player: own.username.clone(),
        side,
        opponent: other.username.clone(),
        rating: own.rating,
        opponent_rating: other.rating,
        result,
        finish,
        speed: match game.time_class.as_str() {
            "bullet" => Speed::Bullet,
            "blitz" => Speed::Blitz,
            "rapid" => Speed::Rapid,
            _ => Speed::Correspondence,
        },
        moves: moves.map(|played| played.moves).unwrap_or_default(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(white: &str, black: &str) -> Game {
        let json = serde_json::json!({
            "url": "https://www.chess.com/game/live/692667823",
            "uuid": "82282996-91e2-11de-8000-000000010001",
            "pgn": "[Event \"Live Chess\"]\n\n1. e4 {[%clk 0:03:00]} 1... e5 1-0\n",
            "end_time": 1_389_052_479, "time_class": "blitz", "rules": "chess",
            "initial_setup": START_FEN,
            "white": {"username": "Learner", "rating": 1354, "result": white},
            "black": {"username": "Rival", "rating": 1167, "result": black},
        });
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn reads_results_from_the_players_point_of_view() {
        for (white, black, result, finish) in [
            ("win", "resigned", GameResult::Win, Finish::Resignation),
            ("checkmated", "win", GameResult::Loss, Finish::Checkmate),
            ("repetition", "repetition", GameResult::Draw, Finish::Repetition),
            (
                "timevsinsufficient",
                "timevsinsufficient",
                GameResult::Draw,
                Finish::Material,
            ),
            ("timeout", "win", GameResult::Loss, Finish::Time),
        ] {
            let read = read(&game(white, black), "learner").unwrap().unwrap();
            assert_eq!((read.result, read.finish), (result, finish), "{white}");
            assert_eq!((read.side, read.moves.len()), (Side::White, 2));
        }
        let read = read(&game("win", "resigned"), "rival").unwrap().unwrap();
        assert_eq!((read.side, read.result), (Side::Black, GameResult::Loss));
        assert_eq!((read.rating, read.opponent.as_str()), (Some(1167), "Learner"));
    }

    #[test]
    fn skips_other_kinds_of_chess() {
        let variant = Game { rules: "bughouse".into(), ..game("win", "resigned") };
        let odds = Game { initial_setup: "8/8 w - -".into(), ..game("win", "resigned") };
        let empty = Game { pgn: String::new(), ..game("win", "resigned") };
        for skipped in [variant, odds, empty] {
            assert!(read(&skipped, "learner").unwrap().is_none());
        }
    }

    #[test]
    fn only_the_month_is_taken_from_an_address() {
        let month = |address| month_of(address);
        assert_eq!(
            month("https://api.chess.com/pub/player/x/games/2026/09"),
            (Some(2026), Some("09".into()))
        );
        assert_eq!(month("https://elsewhere.example/2026/13").1, None);
        assert_eq!(month("nonsense"), (None, None));
    }
}
