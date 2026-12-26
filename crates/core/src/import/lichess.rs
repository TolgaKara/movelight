//! `GET /api/games/user/{name}`: one game in each line, the newest first.
//! See <https://lichess.org/api#tag/games>.

use reqwest::Client;
use reqwest::header::ACCEPT;
use serde::Deserialize;

use super::{Finish, GameResult, ImportedGame, Order, Site, Speed, check};
use crate::lines::Lines;
use crate::position::{Side, parse_san};
use crate::{Error, Result};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Game {
    id: String,
    variant: String,
    speed: String,
    status: String,
    last_move_at: i64,
    players: Players,
    winner: Option<Side>,
    #[serde(default)]
    moves: String,
}

#[derive(Deserialize)]
struct Players {
    white: Player,
    black: Player,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Player {
    user: Option<User>,
    rating: Option<u16>,
    ai_level: Option<u8>,
}

#[derive(Deserialize)]
struct User {
    id: String,
    name: String,
}

impl Player {
    fn name(&self) -> String {
        match (&self.user, self.ai_level) {
            (Some(user), _) => user.name.clone(),
            (None, Some(level)) => format!("Stockfish level {level}"),
            (None, None) => "Anonymous".into(),
        }
    }
}

pub async fn import(
    client: &Client,
    address: &str,
    order: &Order,
    mut take: impl FnMut(ImportedGame) -> Result<()>,
) -> Result<()> {
    let mut query = vec![
        ("max", order.limit.to_string()),
        ("ongoing", "false".into()),
        ("finished", "true".into()),
        ("tags", "false".into()),
        // Ordinary chess at every speed, without the variants.
        ("perfType", "ultraBullet,bullet,blitz,rapid,classical,correspondence".into()),
    ];
    if let Some(after) = order.after {
        query.push(("since", ((after + 1) * 1000).to_string()));
    }
    let response = client
        .get(format!("{address}/api/games/user/{}", order.player))
        .query(&query)
        .header(ACCEPT, "application/x-ndjson")
        .send()
        .await?;
    let mut lines = Lines::new(check(response, "Lichess", &order.player)?);
    while let Some(line) = lines.next().await? {
        if !line.is_empty()
            && let Some(game) = read(&line, &order.player)?
        {
            take(game)?;
        }
    }
    Ok(())
}

/// Returns nothing for games that never began and for other kinds of chess.
fn read(line: &[u8], player: &str) -> Result<Option<ImportedGame>> {
    let game: Game = serde_json::from_slice(line)
        .map_err(|_| Error::Online("Lichess sent a game that cannot be read.".into()))?;
    if game.variant != "standard" {
        return Ok(None);
    }
    let finish = match game.status.as_str() {
        "created" | "started" | "aborted" | "noStart" => return Ok(None),
        "mate" => Finish::Checkmate,
        "resign" => Finish::Resignation,
        "outoftime" => Finish::Time,
        "timeout" => Finish::Abandoned,
        "stalemate" => Finish::Stalemate,
        "draw" => Finish::Agreement,
        "insufficientMaterialClaim" => Finish::Material,
        _ => Finish::Other,
    };
    let is_player = |one: &Player| {
        one.user.as_ref().is_some_and(|user| user.id.eq_ignore_ascii_case(player))
    };
    let (side, own, other) = if is_player(&game.players.white) {
        (Side::White, &game.players.white, &game.players.black)
    } else if is_player(&game.players.black) {
        (Side::Black, &game.players.black, &game.players.white)
    } else {
        return Ok(None);
    };
    let mut board = cozy_chess::Board::default();
    let mut moves = Vec::new();
    for san in game.moves.split_ascii_whitespace() {
        let mv = parse_san(&board, san)?;
        board.play_unchecked(mv);
        moves.push(mv);
    }
    Ok(Some(ImportedGame {
        site: Site::Lichess,
        url: format!("https://lichess.org/{}", game.id),
        site_id: game.id,
        played_at: game.last_move_at / 1000,
        player: own.name(),
        side,
        opponent: other.name(),
        rating: own.rating,
        opponent_rating: other.rating,
        result: match game.winner {
            None => GameResult::Draw,
            Some(winner) if winner == side => GameResult::Win,
            Some(_) => GameResult::Loss,
        },
        finish,
        speed: match game.speed.as_str() {
            "ultraBullet" | "bullet" => Speed::Bullet,
            "blitz" => Speed::Blitz,
            "rapid" => Speed::Rapid,
            "classical" => Speed::Classical,
            _ => Speed::Correspondence,
        },
        moves,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: &str = r#"{"id":"L07dBpjM","rated":true,"variant":"standard","speed":"blitz",
        "perf":"blitz","createdAt":1795636441790,"lastMoveAt":1795636732233,"status":"resign",
        "players":{"white":{"user":{"name":"Rival","id":"rival"},"rating":2300},
        "black":{"user":{"name":"Learner","id":"learner","title":"GM"},"rating":3195}},
        "winner":"black","moves":"b4 g6 Bb2 Nf6 e3 Bg7 Nf3 O-O"}"#;

    #[test]
    fn reads_a_game_from_the_players_point_of_view() {
        let game = read(GAME.as_bytes(), "LEARNER").unwrap().unwrap();
        assert_eq!((game.side, game.result), (Side::Black, GameResult::Win));
        assert_eq!((game.player.as_str(), game.opponent.as_str()), ("Learner", "Rival"));
        assert_eq!((game.rating, game.opponent_rating), (Some(3195), Some(2300)));
        assert_eq!((game.finish, game.speed), (Finish::Resignation, Speed::Blitz));
        assert_eq!((game.played_at, game.moves.len()), (1_795_636_732, 8));
        assert_eq!(
            read(GAME.as_bytes(), "rival").unwrap().unwrap().result,
            GameResult::Loss
        );
    }

    #[test]
    fn skips_variants_games_that_never_began_and_games_of_others() {
        for (from, to) in [
            (r#""variant":"standard""#, r#""variant":"atomic""#),
            (r#""status":"resign""#, r#""status":"aborted""#),
            (r#""status":"resign""#, r#""status":"started""#),
        ] {
            assert!(read(GAME.replace(from, to).as_bytes(), "learner").unwrap().is_none());
        }
        assert!(read(GAME.as_bytes(), "somebody").unwrap().is_none());
        assert!(read(b"{}", "learner").is_err());
    }

    #[test]
    fn names_computer_and_anonymous_opponents() {
        let computer = GAME.replace(
            r#""white":{"user":{"name":"Rival","id":"rival"},"rating":2300}"#,
            r#""white":{"aiLevel":3}"#,
        );
        let game = read(computer.as_bytes(), "learner").unwrap().unwrap();
        assert_eq!(game.opponent, "Stockfish level 3");
        assert_eq!(game.opponent_rating, None);
    }
}
