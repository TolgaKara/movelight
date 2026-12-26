//! The puzzle collection: millions of positions with one winning idea each.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use cozy_chess::{Board, Move};
use rand::seq::index::sample;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::Serialize;
use ts_rs::TS;

use crate::packed::{puzzle_name, puzzle_number, unpack_board, unpack_moves};
use crate::position;
use crate::{Error, Result};

/// Written by the data builder. `shelf` holds the puzzle numbers of one theme and one
/// span of ratings as a list of four-byte integers, so that a random puzzle can be
/// taken without searching through millions of rows.
pub const SCHEMA: &str = "
    CREATE TABLE meta (key TEXT PRIMARY KEY, value ANY NOT NULL) STRICT, WITHOUT ROWID;
    CREATE TABLE theme (
        id INTEGER PRIMARY KEY,
        key TEXT NOT NULL UNIQUE,
        count INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE puzzle (
        number INTEGER PRIMARY KEY,
        rating INTEGER NOT NULL,
        themes BLOB NOT NULL,
        position BLOB NOT NULL,
        moves BLOB NOT NULL
    ) STRICT;
    CREATE TABLE shelf (
        theme INTEGER NOT NULL,
        rating INTEGER NOT NULL,
        numbers BLOB NOT NULL,
        PRIMARY KEY (theme, rating)
    ) STRICT;
";
pub const VERSION: i64 = 1;
/// The span of ratings on one shelf.
pub const SHELF_WIDTH: u16 = 50;
/// The theme that contains every puzzle.
pub const EVERYTHING: &str = "mix";

/// How far from the wanted rating a puzzle may be. Rare themes need a wider search.
const REACH: [i64; 4] = [100, 250, 600, 4_000];
/// How many different puzzles to look at before searching further away.
const TRIES: usize = 200;

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Puzzle {
    /// The name of the puzzle on Lichess.
    pub name: String,
    pub rating: u16,
    pub themes: Vec<String>,
    /// The position before the opponent's last move.
    pub start_fen: String,
    /// The opponent's last move, followed by the solution.
    pub moves: Vec<String>,
}

#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct Theme {
    pub key: String,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ThemeResult {
    pub theme: String,
    pub answered: u32,
    pub solved: u32,
}

pub struct Puzzles {
    database: Mutex<Connection>,
}

impl Puzzles {
    pub fn open(path: &Path) -> Result<Self> {
        let database = open_data(path, VERSION)?;
        Ok(Self { database: Mutex::new(database) })
    }

    fn database(&self) -> MutexGuard<'_, Connection> {
        // Reading cannot leave the connection in a bad state.
        self.database.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn themes(&self) -> Result<Vec<Theme>> {
        let database = self.database();
        let mut query =
            database.prepare_cached("SELECT key, count FROM theme ORDER BY id")?;
        let themes = query
            .query_map([], |row| Ok(Theme { key: row.get(0)?, count: row.get(1)? }))?;
        Ok(themes.collect::<Result<_, _>>()?)
    }

    pub fn get(&self, name: &str) -> Result<Puzzle> {
        let missing = || Error::NotFound(format!("There is no puzzle called {name}."));
        self.by_number(puzzle_number(name).ok_or_else(missing)?)?.ok_or_else(missing)
    }

    /// A random puzzle close to `rating`. Puzzles for which `seen` is true are skipped
    /// as long as there are others.
    pub fn pick(
        &self,
        theme: &str,
        rating: u16,
        seen: impl Fn(u32) -> Result<bool>,
    ) -> Result<Puzzle> {
        let mut fallback = None;
        for reach in REACH {
            let shelves = self.shelves(theme, i64::from(rating), reach)?;
            let total: u32 = shelves.iter().map(|(_, count)| count).sum();
            let total = total as usize;
            for index in sample(&mut rand::rng(), total, TRIES.min(total)) {
                let number = self.take(&shelves, index)?;
                if !seen(number)? {
                    return self.expect(number);
                }
                fallback = Some(number);
            }
        }
        match fallback {
            Some(number) => self.expect(number),
            None => Err(Error::NotFound("There are no puzzles for this theme.".into())),
        }
    }

    /// The shelves within reach with the number of puzzles on each.
    fn shelves(&self, theme: &str, rating: i64, reach: i64) -> Result<Vec<(i64, u32)>> {
        let database = self.database();
        let mut query = database.prepare_cached(
            "SELECT shelf.rowid, length(numbers) / 4
             FROM shelf JOIN theme ON theme.id = shelf.theme
             WHERE theme.key = ?1 AND rating BETWEEN ?2 AND ?3",
        )?;
        let width = i64::from(SHELF_WIDTH);
        let shelves = query.query_map(
            params![theme, rating - reach - width + 1, rating + reach],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok(shelves.collect::<Result<_, _>>()?)
    }

    fn take(&self, shelves: &[(i64, u32)], mut index: usize) -> Result<u32> {
        for &(shelf, count) in shelves {
            let count = count as usize;
            if index < count {
                let bytes: [u8; 4] = self
                    .database()
                    .prepare_cached(
                        "SELECT substr(numbers, ?2 * 4 + 1, 4) FROM shelf WHERE rowid = ?1",
                    )?
                    .query_row(params![shelf, index], |row| row.get(0))?;
                return Ok(u32::from_le_bytes(bytes));
            }
            index -= count;
        }
        Err(Error::Data("the puzzle index is damaged".into()))
    }

    fn expect(&self, number: u32) -> Result<Puzzle> {
        self.by_number(number)?
            .ok_or_else(|| Error::Data("the puzzle index is damaged".into()))
    }

    fn by_number(&self, number: u32) -> Result<Option<Puzzle>> {
        type Row = (u16, Vec<u8>, Vec<u8>, Vec<u8>);
        let row: Option<Row> = self
            .database()
            .prepare_cached(
                "SELECT rating, themes, position, moves FROM puzzle WHERE number = ?1",
            )?
            .query_row([number], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .optional()?;
        let Some((rating, themes, position, moves)) = row else {
            return Ok(None);
        };
        let board = unpack_board(&position)?;
        let moves = unpack_moves(&board, &moves)?;
        Ok(Some(Puzzle {
            name: puzzle_name(number),
            rating,
            themes: self.theme_keys(&themes)?,
            start_fen: board.to_string(),
            moves: write_moves(&board, &moves),
        }))
    }

    /// How the player did with each theme, for the given puzzle numbers and results. The
    /// most frequent theme comes first.
    pub fn theme_results(&self, answers: &[(u32, bool)]) -> Result<Vec<ThemeResult>> {
        let mut results: HashMap<String, ThemeResult> = HashMap::new();
        for &(number, solved) in answers {
            for theme in
                self.by_number(number)?.map(|puzzle| puzzle.themes).unwrap_or_default()
            {
                let result = results.entry(theme.clone()).or_insert(ThemeResult {
                    theme,
                    answered: 0,
                    solved: 0,
                });
                result.answered += 1;
                result.solved += u32::from(solved);
            }
        }
        let mut results: Vec<_> = results.into_values().collect();
        results.sort_by(|a, b| b.answered.cmp(&a.answered).then(a.theme.cmp(&b.theme)));
        Ok(results)
    }

    fn theme_keys(&self, ids: &[u8]) -> Result<Vec<String>> {
        let database = self.database();
        let mut query = database.prepare_cached("SELECT key FROM theme WHERE id = ?1")?;
        let keys = ids.iter().map(|id| query.query_row([id], |row| row.get(0)));
        Ok(keys.collect::<Result<_, _>>()?)
    }
}

fn write_moves(start: &Board, moves: &[Move]) -> Vec<String> {
    let mut board = start.clone();
    moves
        .iter()
        .map(|&mv| {
            let uci = position::uci(&board, mv);
            board.play_unchecked(mv);
            uci
        })
        .collect()
}

/// Opens a file of the data builder for reading and checks that it fits this version.
pub(crate) fn open_data(path: &Path, version: i64) -> Result<Connection> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if !path.is_file() {
        return Err(Error::Data(format!("{name} was not found")));
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let database = Connection::open_with_flags(path, flags)?;
    let found: Option<i64> = database
        .query_row("SELECT value FROM meta WHERE key = 'version'", [], |row| row.get(0))
        .optional()
        .map_err(|_| Error::Data(format!("{name} cannot be read")))?;
    if found != Some(version) {
        return Err(Error::Data(format!("{name} belongs to another version")));
    }
    database.pragma_update(None, "mmap_size", 1_i64 << 30)?;
    Ok(database)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packed::{pack_board, pack_moves};
    use crate::position::{Line, parse_fen};

    const FEN: &str = "q3k1nr/1pp1nQpp/3p4/1P2p3/4P3/B1PP1b2/B5PP/5K2 b k - 0 1";
    const MOVES: [&str; 4] = ["e8d7", "a2e6", "d7d8", "f7f8"];

    /// Three puzzles: two easy forks and one hard mate.
    fn collection() -> Puzzles {
        let database = Connection::open_in_memory().unwrap();
        database.execute_batch(SCHEMA).unwrap();
        for (id, key, count) in [(0, EVERYTHING, 3), (1, "fork", 2), (2, "mateIn2", 1)] {
            database
                .execute("INSERT INTO theme VALUES (?1, ?2, ?3)", params![id, key, count])
                .unwrap();
        }
        let line = Line::parse(FEN, &MOVES).unwrap();
        let position = pack_board(&parse_fen(FEN).unwrap());
        for (number, rating, theme) in [(1_u32, 1000, 1_u8), (2, 1040, 1), (3, 2300, 2)] {
            database
                .execute(
                    "INSERT INTO puzzle VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![number, rating, [theme], position, pack_moves(&line.moves)],
                )
                .unwrap();
        }
        let list = |numbers: &[u32]| -> Vec<u8> {
            numbers.iter().flat_map(|number| number.to_le_bytes()).collect()
        };
        for (theme, rating, numbers) in [
            (0, 1000, list(&[1, 2])),
            (0, 2300, list(&[3])),
            (1, 1000, list(&[1, 2])),
            (2, 2300, list(&[3])),
        ] {
            database
                .execute(
                    "INSERT INTO shelf VALUES (?1, ?2, ?3)",
                    params![theme, rating, numbers],
                )
                .unwrap();
        }
        Puzzles { database: Mutex::new(database) }
    }

    #[test]
    fn a_puzzle_comes_back_as_it_was_stored() {
        let puzzle = collection().get("00003").unwrap();
        assert_eq!(puzzle.start_fen, FEN);
        assert_eq!(puzzle.moves, MOVES);
        assert_eq!((puzzle.rating, puzzle.themes), (2300, vec!["mateIn2".to_owned()]));
    }

    #[test]
    fn puzzles_near_the_wanted_rating_come_first() {
        let puzzles = collection();
        for _ in 0..50 {
            let puzzle = puzzles.pick(EVERYTHING, 1020, |_| Ok(false)).unwrap();
            assert!(puzzle.rating < 1100);
        }
    }

    #[test]
    fn seen_puzzles_are_skipped_until_nothing_else_is_left() {
        let puzzles = collection();
        for _ in 0..50 {
            assert_eq!(puzzles.pick("fork", 1000, |n| Ok(n == 1)).unwrap().name, "00002");
        }
        assert!(puzzles.pick("fork", 1000, |_| Ok(true)).is_ok());
        // The hard puzzle is the only new one, so the search widens until it is found.
        assert_eq!(puzzles.pick(EVERYTHING, 1000, |n| Ok(n < 3)).unwrap().name, "00003");
    }

    #[test]
    fn results_are_counted_by_theme() {
        let answers = [(1, true), (2, false), (3, true), (99, true)];
        let results = collection().theme_results(&answers).unwrap();
        let result = |theme: &str, answered, solved| ThemeResult {
            theme: theme.into(),
            answered,
            solved,
        };
        assert_eq!(results, [result("fork", 2, 1), result("mateIn2", 1, 1)]);
    }

    #[test]
    fn unknown_themes_and_names_are_reported() {
        let puzzles = collection();
        assert!(matches!(
            puzzles.pick("juggling", 1500, |_| Ok(false)),
            Err(Error::NotFound(_))
        ));
        for name in ["zzzzz", "", "no such puzzle"] {
            assert!(matches!(puzzles.get(name), Err(Error::NotFound(_))), "{name}");
        }
    }

    #[test]
    fn missing_data_is_explained() {
        let error = Puzzles::open(Path::new("/nowhere/puzzles.db")).err().unwrap();
        assert_eq!(
            error.to_string(),
            "The training data is missing or out of date: puzzles.db was not found"
        );
    }
}
