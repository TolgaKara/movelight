//! Puzzles, repetitions and mate endings.

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use ts_rs::TS;

use super::Store;
use crate::Result;
use crate::mates::Ending;
use crate::training::{CardKind, Schedule, new_rating};

/// Used until the player says how strong they are.
const DEFAULT_RATING: u16 = 1200;

/// The effect of an answered puzzle on the rating.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Answered {
    pub rating: u16,
    pub change: i16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct DueCard {
    pub kind: CardKind,
    /// A puzzle name, the number of a mistake, or a colour with the moves of an opening.
    pub subject: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct DueCount {
    pub kind: CardKind,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct DayRating {
    /// Such as `2026-12-26`, in the player's time zone.
    pub day: String,
    pub rating: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct EndingRecord {
    pub ending: Ending,
    pub played: u32,
    pub won: u32,
    /// The fewest moves needed for mate.
    pub best: Option<u32>,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Progress {
    pub rating: u16,
    pub answered: u32,
    pub solved: u32,
    pub answered_today: u32,
    /// Days in a row with at least one exercise, up to today or yesterday.
    pub streak: u32,
    /// The rating at the end of each day of practice.
    pub history: Vec<DayRating>,
    pub due: Vec<DueCount>,
    pub endings: Vec<EndingRecord>,
    pub games: u32,
    pub games_to_review: u32,
}

impl Store {
    pub fn rating(&self) -> Result<u16> {
        let last: Option<u16> = self
            .database()
            .prepare_cached("SELECT rating FROM attempt ORDER BY id DESC LIMIT 1")?
            .query_row([], |row| row.get(0))
            .optional()?;
        match last {
            Some(rating) => Ok(rating),
            None => Ok(self.settings()?.start_rating.unwrap_or(DEFAULT_RATING)),
        }
    }

    pub fn has_seen(&self, puzzle: u32) -> Result<bool> {
        Ok(self
            .database()
            .prepare_cached("SELECT 1 FROM attempt WHERE puzzle = ?1")?
            .exists([puzzle])?)
    }

    /// Saves the first answer to a puzzle. Repeating a puzzle does not change the
    /// rating, because the solution is known by then.
    pub fn answer_puzzle(
        &self,
        puzzle: u32,
        puzzle_rating: u16,
        solved: bool,
        millis: u32,
        at: i64,
    ) -> Result<Answered> {
        let before = self.rating()?;
        let database = self.database();
        let count: u32 =
            database.query_row("SELECT count(*) FROM attempt", [], |row| row.get(0))?;
        let rating = new_rating(before, puzzle_rating, solved, count);
        database.execute(
            "INSERT INTO attempt (puzzle, puzzle_rating, solved, rating, millis, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![puzzle, puzzle_rating, solved, rating, millis, at],
        )?;
        remember_practice(&database, at)?;
        Ok(Answered { rating, change: rating.cast_signed() - before.cast_signed() })
    }

    /// Plans the next repetition. Something new is only planned if `create` is set.
    pub fn answer_card(
        &self,
        kind: CardKind,
        subject: &str,
        correct: bool,
        create: bool,
        at: i64,
    ) -> Result<()> {
        let database = self.database();
        remember_practice(&database, at)?;
        let current: Option<Schedule> = database
            .query_row(
                "SELECT streak, due FROM card WHERE kind = ?1 AND subject = ?2",
                [kind.key(), subject],
                |row| Ok(Schedule { streak: row.get(0)?, due: row.get(1)? }),
            )
            .optional()?;
        let next = match current {
            Some(schedule) => schedule.next(correct, at),
            None if create => Schedule::first(correct, at),
            None => return Ok(()),
        };
        database.execute(
            "INSERT INTO card (kind, subject, streak, due) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (kind, subject)
             DO UPDATE SET streak = excluded.streak, due = excluded.due",
            params![kind.key(), subject, next.streak, next.due],
        )?;
        Ok(())
    }

    /// The repetition that has waited longest.
    pub fn next_due(&self, kind: CardKind, at: i64) -> Result<Option<DueCard>> {
        Ok(self
            .database()
            .prepare_cached(
                "SELECT subject FROM card WHERE kind = ?1 AND due <= ?2 ORDER BY due LIMIT 1",
            )?
            .query_row(params![kind.key(), at], |row| {
                Ok(DueCard { kind, subject: row.get(0)? })
            })
            .optional()?)
    }

    pub fn finish_ending(
        &self,
        ending: Ending,
        won: bool,
        moves: u32,
        at: i64,
    ) -> Result<()> {
        let database = self.database();
        database.execute(
            "INSERT INTO ending (ending, won, moves, at) VALUES (?1, ?2, ?3, ?4)",
            params![ending_key(ending), won, moves, at],
        )?;
        remember_practice(&database, at)
    }

    /// The numbers of the last answered puzzles and whether they were solved.
    pub fn recent_answers(&self, limit: u32) -> Result<Vec<(u32, bool)>> {
        let database = self.database();
        let mut query = database.prepare_cached(
            "SELECT puzzle, solved FROM attempt ORDER BY id DESC LIMIT ?1",
        )?;
        let answers = query.query_map([limit], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(answers.collect::<Result<_, _>>()?)
    }

    pub fn progress(&self, at: i64) -> Result<Progress> {
        let rating = self.rating()?;
        let database = self.database();
        let today: String = database.query_row(
            "SELECT date(?1, 'unixepoch', 'localtime')",
            [at],
            |row| row.get(0),
        )?;
        let (answered, solved, answered_today) = database.query_row(
            "SELECT count(*), coalesce(sum(solved), 0),
                    coalesce(sum(date(at, 'unixepoch', 'localtime') = ?1), 0)
             FROM attempt",
            [&today],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        let history = database
            .prepare_cached(
                "SELECT date(at, 'unixepoch', 'localtime') AS day, rating FROM attempt
                 WHERE id IN (
                     SELECT max(id) FROM attempt GROUP BY date(at, 'unixepoch', 'localtime')
                 )
                 ORDER BY id",
            )?
            .query_map([], |row| Ok(DayRating { day: row.get(0)?, rating: row.get(1)? }))?
            .collect::<Result<_, _>>()?;
        let mut due = Vec::new();
        for kind in CardKind::ALL {
            let count = database
                .prepare_cached("SELECT count(*) FROM card WHERE kind = ?1 AND due <= ?2")?
                .query_row(params![kind.key(), at], |row| row.get(0))?;
            due.push(DueCount { kind, count });
        }
        let mut records = BTreeMap::new();
        for row in database
            .prepare_cached(
                "SELECT ending, count(*), sum(won), min(CASE WHEN won THEN moves END)
                 FROM ending GROUP BY ending",
            )?
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, (row.get(1)?, row.get(2)?, row.get(3)?)))
            })?
        {
            let (key, record) = row?;
            records.insert(key, record);
        }
        let endings = Ending::ALL
            .into_iter()
            .map(|ending| {
                let (played, won, best) =
                    records.get(&ending_key(ending)).copied().unwrap_or_default();
                EndingRecord { ending, played, won, best }
            })
            .collect();
        let (games, games_to_review) = database.query_row(
            "SELECT count(*), count(*) - count(review.game)
             FROM game LEFT JOIN review ON review.game = game.id",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        // Numbers the days of practice and finds the unbroken run that reaches today or
        // yesterday, so that the streak does not look lost before today's practice.
        let streak = database.query_row(
            "WITH run AS (
                 SELECT day, julianday(day) - row_number() OVER (ORDER BY day) AS run
                 FROM practice
             )
             SELECT count(*) FROM run
             WHERE run = (SELECT run FROM run ORDER BY day DESC LIMIT 1)
               AND (SELECT max(day) FROM practice) >= date(?1, '-1 day')",
            [&today],
            |row| row.get(0),
        )?;
        Ok(Progress {
            rating,
            answered,
            solved,
            answered_today,
            streak,
            history,
            due,
            endings,
            games,
            games_to_review,
        })
    }
}

fn remember_practice(database: &Connection, at: i64) -> Result<()> {
    database
        .prepare_cached(
            "INSERT OR IGNORE INTO practice VALUES (date(?1, 'unixepoch', 'localtime'))",
        )?
        .execute([at])?;
    Ok(())
}

fn ending_key(ending: Ending) -> String {
    match serde_json::to_value(ending) {
        Ok(serde_json::Value::String(key)) => key,
        _ => unreachable!("an ending is written as its name"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Settings;

    const DAY: i64 = 86_400;
    /// Noon in Greenwich, which is not close to midnight in most time zones.
    const NOON: i64 = 1_790_000_000 - 1_790_000_000 % DAY + DAY / 2;

    #[test]
    fn answers_move_the_rating_from_the_players_own_starting_point() {
        let store = Store::in_memory().unwrap();
        assert_eq!(store.rating().unwrap(), DEFAULT_RATING);
        store
            .save_settings(&Settings { start_rating: Some(1500), ..Settings::default() })
            .unwrap();
        let answered = store.answer_puzzle(1, 1500, true, 9_000, NOON).unwrap();
        assert_eq!(answered, Answered { rating: 1530, change: 30 });
        let answered = store.answer_puzzle(2, 1530, false, 9_000, NOON).unwrap();
        assert_eq!(answered, Answered { rating: 1500, change: -30 });
        assert_eq!(store.rating().unwrap(), 1500);
        assert!(store.has_seen(1).unwrap() && !store.has_seen(3).unwrap());
        assert_eq!(store.recent_answers(5).unwrap(), [(2, false), (1, true)]);
    }

    #[test]
    fn a_failed_exercise_comes_back_soon_and_a_solved_one_later() {
        let store = Store::in_memory().unwrap();
        let answer = |correct, create, at| {
            store.answer_card(CardKind::Puzzle, "00sHx", correct, create, at).unwrap();
        };
        let due =
            |at| store.next_due(CardKind::Puzzle, at).unwrap().map(|card| card.subject);

        answer(true, false, NOON);
        assert_eq!(due(NOON + 999 * DAY), None, "solved at once, nothing to repeat");
        answer(false, true, NOON);
        assert_eq!(due(NOON + 60), None);
        assert_eq!(due(NOON + 601).as_deref(), Some("00sHx"));
        answer(true, false, NOON + 601);
        assert_eq!(due(NOON + DAY / 2), None);
        assert!(due(NOON + 601 + DAY).is_some());
        assert_eq!(store.next_due(CardKind::Mistake, NOON + 999 * DAY).unwrap(), None);
    }

    #[test]
    fn progress_counts_days_in_a_row() {
        let store = Store::in_memory().unwrap();
        for (puzzle, day) in [(1, -5), (2, -2), (3, -1), (4, -1)] {
            store.answer_puzzle(puzzle, 1200, true, 1_000, NOON + day * DAY).unwrap();
        }
        let progress = store.progress(NOON).unwrap();
        assert_eq!(
            (progress.answered, progress.solved, progress.answered_today),
            (4, 4, 0)
        );
        assert_eq!(progress.streak, 2, "today still counts");
        assert_eq!(progress.history.len(), 3);
        assert_eq!(progress.history[2].rating, progress.rating);
        assert_eq!(store.progress(NOON + 5 * DAY).unwrap().streak, 0);

        store.finish_ending(Ending::Queen, true, 9, NOON).unwrap();
        assert_eq!(store.progress(NOON).unwrap().streak, 3);
    }

    #[test]
    fn repeating_a_card_does_not_erase_the_earlier_days() {
        let store = Store::in_memory().unwrap();
        for day in 0..3 {
            let at = NOON + day * DAY;
            store.answer_card(CardKind::Opening, "white e2e4", true, true, at).unwrap();
        }
        assert_eq!(store.progress(NOON + 2 * DAY).unwrap().streak, 3);
    }

    #[test]
    fn an_empty_file_has_progress_too() {
        let progress = Store::in_memory().unwrap().progress(NOON).unwrap();
        assert_eq!((progress.answered, progress.streak, progress.games), (0, 0, 0));
        assert_eq!(progress.endings.len(), Ending::ALL.len());
        assert!(progress.due.iter().all(|due| due.count == 0));
    }

    #[test]
    fn endings_keep_the_quickest_win() {
        let store = Store::in_memory().unwrap();
        for (won, moves) in [(true, 12), (false, 3), (true, 9)] {
            store.finish_ending(Ending::Rook, won, moves, NOON).unwrap();
        }
        let progress = store.progress(NOON).unwrap();
        let record =
            progress.endings.iter().find(|one| one.ending == Ending::Rook).unwrap();
        assert_eq!((record.played, record.won, record.best), (3, 2, Some(9)));
    }
}
