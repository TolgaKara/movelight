//! The player's own games, their reviews and the mistakes worth repeating.

use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Store;
use crate::import::{Finish, GameResult, ImportedGame, Site, Speed};
use crate::packed::{pack_moves, unpack_moves};
use crate::position::{Side, uci};
use crate::review::{Review, ReviewedMove};
use crate::score::for_color;
use crate::training::CardKind;
use crate::{Error, Result};

/// Only the costliest mistakes of a game are repeated. More would bury the lesson.
const MISTAKES_PER_GAME: usize = 3;

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameSummary {
    pub id: u32,
    pub site: Site,
    pub url: String,
    #[ts(type = "number")]
    pub played_at: i64,
    pub side: Side,
    pub player: String,
    pub opponent: String,
    pub rating: Option<u16>,
    pub opponent_rating: Option<u16>,
    pub result: GameResult,
    pub finish: Finish,
    pub speed: Speed,
    pub opening: String,
    pub reviewed: bool,
    /// The player's accuracy. Missing before the review and in games without moves.
    pub accuracy: Option<f64>,
}

#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct GameRecord {
    pub summary: GameSummary,
    pub moves: Vec<String>,
    pub review: Option<Review>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, TS)]
#[ts(export)]
pub struct GameFilter {
    pub speed: Option<Speed>,
    pub side: Option<Side>,
    pub result: Option<GameResult>,
    /// How many games to skip and how many to return at most.
    pub skip: u32,
    pub take: u32,
}

/// A position from one of the player's games in which there was a much better move.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MistakeCard {
    pub id: u32,
    pub game: GameSummary,
    /// The moves that lead to the position.
    pub moves: Vec<String>,
    /// What was played instead of the best move, and how it was judged.
    pub played: ReviewedMove,
}

/// How the player scores with an opening.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct OpeningResult {
    pub opening: String,
    pub side: Side,
    pub games: u32,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
}

const SUMMARY: &str =
    "SELECT game.id, site, url, played_at, side, player, opponent, rating,
        opponent_rating, result, ending, speed, opening, review.game IS NOT NULL, accuracy
     FROM game LEFT JOIN review ON review.game = game.id";

impl Store {
    /// Returns false if the game is already there.
    pub fn add_game(&self, game: &ImportedGame, opening: &str) -> Result<bool> {
        let added = self
            .database()
            .prepare_cached(
                "INSERT OR IGNORE INTO game (site, site_id, url, played_at, player, side,
                     opponent, rating, opponent_rating, result, ending, speed, opening, moves)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            )?
            .execute(params![
                key(&game.site)?,
                game.site_id,
                game.url,
                game.played_at,
                game.player,
                key(&game.side)?,
                game.opponent,
                game.rating,
                game.opponent_rating,
                key(&game.result)?,
                key(&game.finish)?,
                key(&game.speed)?,
                opening,
                pack_moves(&game.moves),
            ])?;
        Ok(added == 1)
    }

    /// How many games of this player are here, and when the newest of them ended.
    pub fn imported(&self, site: Site, player: &str) -> Result<(usize, Option<i64>)> {
        Ok(self.database().query_row(
            "SELECT count(*), max(played_at) FROM game
             WHERE site = ?1 AND player = ?2 COLLATE NOCASE",
            [key(&site)?.as_str(), player],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?)
    }

    pub fn games(&self, filter: GameFilter) -> Result<Vec<GameSummary>> {
        let database = self.database();
        let mut query = database.prepare_cached(&format!(
            "{SUMMARY}
             WHERE (?1 IS NULL OR speed = ?1)
               AND (?2 IS NULL OR side = ?2)
               AND (?3 IS NULL OR result = ?3)
             ORDER BY played_at DESC, game.id DESC LIMIT ?4 OFFSET ?5"
        ))?;
        let games = query.query_map(
            params![
                filter.speed.as_ref().map(key).transpose()?,
                filter.side.as_ref().map(key).transpose()?,
                filter.result.as_ref().map(key).transpose()?,
                filter.take,
                filter.skip
            ],
            read_summary,
        )?;
        Ok(games.collect::<Result<_, _>>()?)
    }

    pub fn game(&self, id: u32) -> Result<GameRecord> {
        let missing = || Error::NotFound("This game does not exist.".into());
        let database = self.database();
        let summary = database
            .prepare_cached(&format!("{SUMMARY} WHERE game.id = ?1"))?
            .query_row([id], read_summary)
            .optional()?
            .ok_or_else(missing)?;
        let (moves, review): (Vec<u8>, Option<String>) = database.query_row(
            "SELECT moves, review FROM game LEFT JOIN review ON review.game = game.id
             WHERE game.id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let mut board = cozy_chess::Board::default();
        let moves = unpack_moves(&board, &moves)?
            .into_iter()
            .map(|mv| {
                let text = uci(&board, mv);
                board.play_unchecked(mv);
                text
            })
            .collect();
        let review = review.map(|json| serde_json::from_str(&json)).transpose()?;
        Ok(GameRecord { summary, moves, review })
    }

    /// The newest games that have not been reviewed yet.
    pub fn unreviewed(&self, limit: u32) -> Result<Vec<u32>> {
        let database = self.database();
        let mut query = database.prepare_cached(
            "SELECT game.id FROM game LEFT JOIN review ON review.game = game.id
             WHERE review.game IS NULL ORDER BY played_at DESC, game.id DESC LIMIT ?1",
        )?;
        let ids = query.query_map([limit], |row| row.get(0))?;
        Ok(ids.collect::<Result<_, _>>()?)
    }

    /// Saves a review and plans the player's worst mistakes for repetition.
    pub fn save_review(&self, id: u32, review: &Review, at: i64) -> Result<()> {
        let side = self.game(id)?.summary.side;
        let accuracy = match side {
            Side::White => review.white.accuracy,
            Side::Black => review.black.accuracy,
        };
        let mistakes = worst_mistakes(review, side);
        let json = serde_json::to_string(review)?;

        let mut database = self.database();
        let change = database.transaction()?;
        change.execute(
            "INSERT OR REPLACE INTO review (game, accuracy, review) VALUES (?1, ?2, ?3)",
            params![id, accuracy, json],
        )?;
        for ply in mistakes {
            let added = change.execute(
                "INSERT OR IGNORE INTO mistake (game, ply) VALUES (?1, ?2)",
                params![id, ply],
            )?;
            if added == 1 {
                change.execute(
                    "INSERT INTO card (kind, subject, streak, due) VALUES (?1, ?2, 0, ?3)",
                    params![
                        CardKind::Mistake.key(),
                        change.last_insert_rowid().to_string(),
                        at
                    ],
                )?;
            }
        }
        change.commit()?;
        Ok(())
    }

    pub fn mistake(&self, id: u32) -> Result<MistakeCard> {
        let missing = || Error::NotFound("This position does not exist any more.".into());
        let found: Option<(u32, usize)> = self
            .database()
            .query_row("SELECT game, ply FROM mistake WHERE id = ?1", [id], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()?;
        let (game, ply) = found.ok_or_else(missing)?;
        let mut record = self.game(game)?;
        let played = record
            .review
            .and_then(|review| review.moves.into_iter().nth(ply))
            .ok_or_else(missing)?;
        record.moves.truncate(ply);
        Ok(MistakeCard { id, game: record.summary, moves: record.moves, played })
    }

    /// Results by opening family, the most played first.
    pub fn opening_results(&self) -> Result<Vec<OpeningResult>> {
        let database = self.database();
        let mut query = database.prepare_cached(
            "SELECT CASE instr(opening, ':')
                        WHEN 0 THEN opening
                        ELSE substr(opening, 1, instr(opening, ':') - 1)
                    END AS family,
                    side, count(*), sum(result = 'win'), sum(result = 'draw'),
                    sum(result = 'loss')
             FROM game WHERE opening <> ''
             GROUP BY family, side ORDER BY count(*) DESC, family, side",
        )?;
        let results = query.query_map([], |row| {
            Ok(OpeningResult {
                opening: row.get(0)?,
                side: read(row, 1)?,
                games: row.get(2)?,
                wins: row.get(3)?,
                draws: row.get(4)?,
                losses: row.get(5)?,
            })
        })?;
        Ok(results.collect::<Result<_, _>>()?)
    }
}

/// The plies of the player's costliest moves.
fn worst_mistakes(review: &Review, side: Side) -> Vec<usize> {
    let mut before = review.start_chances;
    let mut mistakes = Vec::new();
    for (ply, one) in review.moves.iter().enumerate() {
        let mover = if ply % 2 == 0 { Side::White } else { Side::Black };
        if mover == side && one.verdict.is_costly() {
            let loss =
                for_color(before, side.into()) - for_color(one.white_chances, side.into());
            mistakes.push((ply, loss));
        }
        before = one.white_chances;
    }
    mistakes.sort_by(|a, b| b.1.total_cmp(&a.1));
    mistakes.into_iter().take(MISTAKES_PER_GAME).map(|(ply, _)| ply).collect()
}

fn read_summary(row: &Row) -> rusqlite::Result<GameSummary> {
    Ok(GameSummary {
        id: row.get(0)?,
        site: read(row, 1)?,
        url: row.get(2)?,
        played_at: row.get(3)?,
        side: read(row, 4)?,
        player: row.get(5)?,
        opponent: row.get(6)?,
        rating: row.get(7)?,
        opponent_rating: row.get(8)?,
        result: read(row, 9)?,
        finish: read(row, 10)?,
        speed: read(row, 11)?,
        opening: row.get(12)?,
        reviewed: row.get(13)?,
        accuracy: row.get(14)?,
    })
}

/// Writes a choice by its name, the same one the interface uses.
fn key(value: &impl Serialize) -> Result<String> {
    match serde_json::to_value(value)? {
        serde_json::Value::String(name) => Ok(name),
        _ => Err(Error::Data("this value has no name".into())),
    }
}

fn read<T: serde::de::DeserializeOwned>(row: &Row, index: usize) -> rusqlite::Result<T> {
    let name: String = row.get(index)?;
    serde_json::from_value(serde_json::Value::String(name)).map_err(|error| {
        let kind = rusqlite::types::Type::Text;
        rusqlite::Error::FromSqlConversionFailure(index, kind, Box::new(error))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::position::{Line, START_FEN};
    use crate::review::{Performance, Verdict};

    fn game(id: &str, side: Side, result: GameResult) -> ImportedGame {
        let line = Line::parse(START_FEN, &["e2e4", "e7e5", "g1f3", "b8c6"]).unwrap();
        ImportedGame {
            site: Site::Lichess,
            site_id: id.into(),
            url: format!("https://lichess.org/{id}"),
            played_at: 1_790_000_000,
            player: "Learner".into(),
            side,
            opponent: "Rival".into(),
            rating: Some(1500),
            opponent_rating: None,
            result,
            finish: Finish::Resignation,
            speed: Speed::Blitz,
            moves: line.moves,
        }
    }

    fn review(chances: &[(f64, Verdict)]) -> Review {
        let performance =
            Performance { accuracy: Some(80.0), inaccuracies: 0, mistakes: 0, blunders: 0 };
        Review {
            start_chances: 50.0,
            moves: chances
                .iter()
                .map(|&(white_chances, verdict)| ReviewedMove {
                    uci: "e2e4".into(),
                    san: "e4".into(),
                    verdict,
                    white_chances,
                    score: None,
                    best: "d2d4".into(),
                    best_line: vec!["d4".into()],
                })
                .collect(),
            white: performance,
            black: performance,
        }
    }

    #[test]
    fn a_game_is_added_once_and_comes_back_complete() {
        let store = Store::in_memory().unwrap();
        let game = game("abc", Side::Black, GameResult::Win);
        assert!(store.add_game(&game, "Open Game").unwrap());
        assert!(!store.add_game(&game, "Open Game").unwrap());

        let games = store.games(GameFilter { take: 10, ..GameFilter::default() }).unwrap();
        assert_eq!(games.len(), 1);
        assert!(!games[0].reviewed);
        let record = store.game(games[0].id).unwrap();
        assert_eq!(record.moves, ["e2e4", "e7e5", "g1f3", "b8c6"]);
        assert_eq!(record.summary.side, Side::Black);
        assert_eq!(record.summary.opponent_rating, None);
        let imported = |site| store.imported(site, "learner").unwrap();
        assert_eq!(imported(Site::Lichess), (1, Some(1_790_000_000)));
        assert_eq!(imported(Site::Chesscom), (0, None));
        assert!(store.game(99).is_err());
    }

    #[test]
    fn games_can_be_filtered() {
        let store = Store::in_memory().unwrap();
        for (id, side, result) in [
            ("a", Side::White, GameResult::Win),
            ("b", Side::Black, GameResult::Loss),
            ("c", Side::White, GameResult::Loss),
        ] {
            store.add_game(&game(id, side, result), "").unwrap();
        }
        let count = |filter| store.games(GameFilter { take: 10, ..filter }).unwrap().len();
        assert_eq!(count(GameFilter::default()), 3);
        assert_eq!(count(GameFilter { side: Some(Side::White), ..Default::default() }), 2);
        assert_eq!(
            count(GameFilter { result: Some(GameResult::Loss), ..Default::default() }),
            2
        );
        assert_eq!(
            count(GameFilter { speed: Some(Speed::Rapid), ..Default::default() }),
            0
        );
        assert_eq!(count(GameFilter { skip: 2, ..Default::default() }), 1);
    }

    #[test]
    fn a_review_plans_only_the_players_own_mistakes() {
        let store = Store::in_memory().unwrap();
        store.add_game(&game("abc", Side::White, GameResult::Loss), "").unwrap();
        assert_eq!(store.unreviewed(5).unwrap(), [1]);
        let review = review(&[
            (50.0, Verdict::Best),
            (75.0, Verdict::Blunder),
            (40.0, Verdict::Blunder),
            (40.0, Verdict::Good),
        ]);
        store.save_review(1, &review, 100).unwrap();
        store.save_review(1, &review, 200).unwrap();

        assert_eq!(store.unreviewed(5).unwrap(), [] as [u32; 0]);
        let card = store.next_due(CardKind::Mistake, 300).unwrap().unwrap();
        let mistake = store.mistake(card.subject.parse().unwrap()).unwrap();
        assert_eq!(mistake.moves, ["e2e4", "e7e5"]);
        assert_eq!(mistake.played.verdict, Verdict::Blunder);
        assert!(mistake.game.reviewed);
        let progress = store.progress(300).unwrap();
        let due = progress.due.iter().find(|due| due.kind == CardKind::Mistake).unwrap();
        assert_eq!((due.count, progress.games, progress.games_to_review), (1, 1, 0));
    }

    #[test]
    fn only_the_costliest_mistakes_are_kept() {
        let mut chances = vec![(50.0, Verdict::Good); 12];
        for (ply, after) in [(0, 38.0), (4, 10.0), (6, 35.0), (8, 20.0), (3, 90.0)] {
            chances[ply] = (after, Verdict::Blunder);
        }
        assert_eq!(worst_mistakes(&review(&chances), Side::White), [4, 8, 6]);
        assert_eq!(worst_mistakes(&review(&chances), Side::Black), [3]);
    }

    #[test]
    fn results_are_grouped_by_opening_family() {
        let store = Store::in_memory().unwrap();
        for (id, result, opening) in [
            ("a", GameResult::Win, "Sicilian Defense: Najdorf Variation"),
            ("b", GameResult::Loss, "Sicilian Defense"),
            ("c", GameResult::Draw, "Italian Game"),
            ("d", GameResult::Draw, ""),
        ] {
            store.add_game(&game(id, Side::White, result), opening).unwrap();
        }
        let results = store.opening_results().unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(
            results[0],
            OpeningResult {
                opening: "Sicilian Defense".into(),
                side: Side::White,
                games: 2,
                wins: 1,
                draws: 0,
                losses: 1
            }
        );
    }
}
