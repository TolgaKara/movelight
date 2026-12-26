//! The opening book: every named opening, what strong players play in each position, and
//! the games in which they played it.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use cozy_chess::Board;
use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::packed::{unpack_move, unpack_moves};
use crate::position::{self, Line, book_key};
use crate::puzzles::open_data;
use crate::{Error, Result};

/// Written by the data builder. Positions are identified by `position::book_key`.
/// `model.games` lists up to four games as four-byte integers.
pub const SCHEMA: &str = "
    CREATE TABLE meta (key TEXT PRIMARY KEY, value ANY NOT NULL) STRICT, WITHOUT ROWID;
    CREATE TABLE opening (
        id INTEGER PRIMARY KEY,
        eco TEXT NOT NULL,
        name TEXT NOT NULL,
        position INTEGER NOT NULL,
        moves BLOB NOT NULL,
        games INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX opening_position ON opening (position);
    CREATE TABLE reply (
        position INTEGER NOT NULL,
        move INTEGER NOT NULL,
        white INTEGER NOT NULL,
        draws INTEGER NOT NULL,
        black INTEGER NOT NULL,
        rating INTEGER NOT NULL,
        PRIMARY KEY (position, move)
    ) STRICT, WITHOUT ROWID;
    CREATE TABLE player (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE) STRICT;
    CREATE TABLE event (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE) STRICT;
    CREATE TABLE game (
        id INTEGER PRIMARY KEY,
        white INTEGER NOT NULL,
        black INTEGER NOT NULL,
        white_rating INTEGER NOT NULL,
        black_rating INTEGER NOT NULL,
        result INTEGER NOT NULL,
        year INTEGER NOT NULL,
        event INTEGER NOT NULL,
        moves BLOB NOT NULL
    ) STRICT;
    CREATE TABLE model (position INTEGER PRIMARY KEY, games BLOB NOT NULL) STRICT;
";
pub const VERSION: i64 = 1;

/// A move needs this many games before it counts as theory.
const THEORY_GAMES: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Outcome {
    White,
    Draw,
    Black,
}

impl Outcome {
    pub fn parse(result: &str) -> Option<Self> {
        match result {
            "1-0" => Some(Self::White),
            "1/2-1/2" => Some(Self::Draw),
            "0-1" => Some(Self::Black),
            _ => None,
        }
    }

    /// The number that stands for the outcome in the database.
    pub fn code(self) -> u8 {
        self as u8
    }

    fn from_code(code: u8) -> Self {
        match code {
            0 => Self::White,
            1 => Self::Draw,
            _ => Self::Black,
        }
    }
}

#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct Opening {
    pub id: u32,
    pub eco: String,
    pub name: String,
    /// How many of the collected games reached this opening.
    pub games: u32,
}

#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct OpeningLine {
    pub opening: Opening,
    /// In engine notation, from the starting position.
    pub moves: Vec<String>,
    pub san: Vec<String>,
}

/// What strong players did in one position.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct BookPage {
    pub opening: Option<Opening>,
    pub games: u32,
    /// The most popular move first.
    pub replies: Vec<Reply>,
    pub models: Vec<MasterGame>,
}

#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct Reply {
    pub uci: String,
    pub san: String,
    /// Games won by White, drawn, and won by Black.
    pub white: u32,
    pub draws: u32,
    pub black: u32,
    /// The average rating of the players who chose the move.
    pub rating: u16,
}

impl Reply {
    fn games(&self) -> u32 {
        self.white + self.draws + self.black
    }
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MasterGame {
    pub id: u32,
    pub white: String,
    pub black: String,
    pub white_rating: u16,
    pub black_rating: u16,
    pub outcome: Outcome,
    pub year: u16,
    pub event: String,
}

#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct MasterGameMoves {
    pub game: MasterGame,
    pub moves: Vec<String>,
}

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[ts(export)]
pub struct BookSize {
    pub openings: u32,
    pub games: u32,
}

const GAME_COLUMNS: &str = "game.id, white.name, black.name, white_rating, black_rating, \
     result, year, event.name, moves
     FROM game
     JOIN player AS white ON white.id = game.white
     JOIN player AS black ON black.id = game.black
     JOIN event ON event.id = game.event";

pub struct Book {
    database: Mutex<Connection>,
}

impl Book {
    pub fn open(path: &Path) -> Result<Self> {
        let database = open_data(path, VERSION)?;
        // The keys come from the chess library. If it ever counts differently, the book
        // would look empty instead of broken.
        let start: i64 = database.query_row(
            "SELECT value FROM meta WHERE key = 'start'",
            [],
            |row| row.get(0),
        )?;
        if start != book_key(&Board::default()) {
            return Err(Error::Data("book.db belongs to another version".into()));
        }
        Ok(Self { database: Mutex::new(database) })
    }

    fn database(&self) -> MutexGuard<'_, Connection> {
        // Reading cannot leave the connection in a bad state.
        self.database.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn size(&self) -> Result<BookSize> {
        Ok(self.database().query_row(
            "SELECT (SELECT count(*) FROM opening), (SELECT count(*) FROM game)",
            [],
            |row| Ok(BookSize { openings: row.get(0)?, games: row.get(1)? }),
        )?)
    }

    /// The page for the last position of `line`.
    pub fn page(&self, line: &Line) -> Result<BookPage> {
        let board = line.last();
        let replies = self.replies(&board)?;
        Ok(BookPage {
            opening: self.opening_of(line)?,
            games: replies.iter().map(Reply::games).sum(),
            replies,
            models: self.models(&board)?,
        })
    }

    pub fn replies(&self, board: &Board) -> Result<Vec<Reply>> {
        let database = self.database();
        let mut query = database.prepare_cached(
            "SELECT move, white, draws, black, rating FROM reply WHERE position = ?1
             ORDER BY white + draws + black DESC, move",
        )?;
        let mut rows = query.query([book_key(board)])?;
        let mut replies = Vec::new();
        while let Some(row) = rows.next()? {
            let mv = unpack_move(row.get(0)?)?;
            // Two positions could share a key by chance. Then the moves do not fit.
            if board.is_legal(mv) {
                replies.push(Reply {
                    uci: position::uci(board, mv),
                    san: position::san(board, mv),
                    white: row.get(1)?,
                    draws: row.get(2)?,
                    black: row.get(3)?,
                    rating: row.get(4)?,
                });
            }
        }
        Ok(replies)
    }

    /// Whether strong players play this move here regularly.
    pub fn is_theory(&self, board: &Board, uci: &str) -> Result<bool> {
        let replies = self.replies(board)?;
        Ok(replies.iter().any(|reply| reply.uci == uci && reply.games() >= THEORY_GAMES))
    }

    fn models(&self, board: &Board) -> Result<Vec<MasterGame>> {
        let database = self.database();
        let games: Option<Vec<u8>> = database
            .prepare_cached("SELECT games FROM model WHERE position = ?1")?
            .query_row([book_key(board)], |row| row.get(0))
            .optional()?;
        let mut query = database
            .prepare_cached(&format!("SELECT {GAME_COLUMNS} WHERE game.id = ?1"))?;
        let games = games.unwrap_or_default();
        let (ids, _) = games.as_chunks::<4>();
        let cards =
            ids.iter().map(|id| query.query_row([u32::from_le_bytes(*id)], read_game));
        Ok(cards.collect::<Result<_, _>>()?)
    }

    /// The most specific opening name that the game has passed through.
    pub fn opening_of(&self, line: &Line) -> Result<Option<Opening>> {
        let database = self.database();
        let mut query = database.prepare_cached(
            "SELECT id, eco, name, games FROM opening WHERE position = ?1
             ORDER BY length(moves), id LIMIT 1",
        )?;
        for board in line.positions().iter().rev() {
            let opening = query.query_row([book_key(board)], read_opening).optional()?;
            if opening.is_some() {
                return Ok(opening);
            }
        }
        Ok(None)
    }

    /// Finds openings by name or ECO code. Every word has to match. Popular ones first.
    /// The moves tell openings with the same name apart.
    pub fn search(&self, text: &str, limit: u32) -> Result<Vec<OpeningLine>> {
        let words: Vec<_> = text.split_whitespace().map(str::to_lowercase).collect();
        let database = self.database();
        let mut query = database.prepare_cached(
            "SELECT id, eco, name, games, moves FROM opening
             ORDER BY games DESC, name, id",
        )?;
        let mut rows = query.query([])?;
        let mut found = Vec::new();
        while found.len() < limit as usize
            && let Some(row) = rows.next()?
        {
            let opening = read_opening(row)?;
            let name = plain(&opening.name);
            let eco = opening.eco.to_lowercase();
            if words.iter().all(|word| name.contains(&plain(word)) || eco == *word) {
                found.push(with_moves(opening, &row.get::<_, Vec<u8>>(4)?)?);
            }
        }
        Ok(found)
    }

    pub fn opening(&self, id: u32) -> Result<OpeningLine> {
        let (opening, moves) = self
            .database()
            .query_row(
                "SELECT id, eco, name, games, moves FROM opening WHERE id = ?1",
                [id],
                |row| Ok((read_opening(row)?, row.get::<_, Vec<u8>>(4)?)),
            )
            .optional()?
            .ok_or_else(|| Error::NotFound("This opening does not exist.".into()))?;
        with_moves(opening, &moves)
    }

    pub fn game(&self, id: u32) -> Result<MasterGameMoves> {
        let (game, moves) = self
            .database()
            .query_row(&format!("SELECT {GAME_COLUMNS} WHERE game.id = ?1"), [id], |row| {
                Ok((read_game(row)?, row.get::<_, Vec<u8>>(8)?))
            })
            .optional()?
            .ok_or_else(|| Error::NotFound("This game does not exist.".into()))?;
        Ok(MasterGameMoves { game, moves: write_moves(&moves)? })
    }
}

fn with_moves(opening: Opening, packed: &[u8]) -> Result<OpeningLine> {
    let moves = write_moves(packed)?;
    let san = position::san_line(&Board::default(), &moves);
    Ok(OpeningLine { opening, moves, san })
}

fn write_moves(packed: &[u8]) -> Result<Vec<String>> {
    let mut board = Board::default();
    let moves = unpack_moves(&board, packed)?.into_iter().map(|mv| {
        let uci = position::uci(&board, mv);
        board.play_unchecked(mv);
        uci
    });
    Ok(moves.collect())
}

fn read_opening(row: &Row) -> rusqlite::Result<Opening> {
    Ok(Opening { id: row.get(0)?, eco: row.get(1)?, name: row.get(2)?, games: row.get(3)? })
}

fn read_game(row: &Row) -> rusqlite::Result<MasterGame> {
    Ok(MasterGame {
        id: row.get(0)?,
        white: row.get(1)?,
        black: row.get(2)?,
        white_rating: row.get(3)?,
        black_rating: row.get(4)?,
        outcome: Outcome::from_code(row.get(5)?),
        year: row.get(6)?,
        event: row.get(7)?,
    })
}

/// Lower case without accents and punctuation, so that "Grunfeld" finds "Grünfeld" and
/// "queens gambit" finds "Queen's Gambit".
fn plain(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|char| !matches!(char, '\'' | '’'))
        .map(|char| match char {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' | 'ć' | 'č' => 'c',
            'ñ' | 'ń' => 'n',
            'š' | 'ś' => 's',
            'ž' | 'ź' | 'ż' => 'z',
            'ł' => 'l',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::params;

    use crate::packed::{pack_move, pack_moves};
    use crate::position::START_FEN;

    fn line(moves: &[&str]) -> Line {
        Line::parse(START_FEN, moves).unwrap()
    }

    fn book() -> Book {
        let database = Connection::open_in_memory().unwrap();
        database.execute_batch(SCHEMA).unwrap();
        for (id, eco, name, games, moves) in [
            (1, "B00", "King's Pawn Game", 90, &["e2e4"][..]),
            (2, "C40", "King's Knight Opening", 40, &["e2e4", "e7e5", "g1f3"]),
            (
                3,
                "D80",
                "Grünfeld Defense",
                25,
                &["d2d4", "g8f6", "c2c4", "g7g6", "b1c3", "d7d5"],
            ),
        ] {
            let line = line(moves);
            database
                .execute(
                    "INSERT INTO opening VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        id,
                        eco,
                        name,
                        book_key(&line.last()),
                        pack_moves(&line.moves),
                        games
                    ],
                )
                .unwrap();
        }
        let start = book_key(&Board::default());
        for (uci, white, draws, black) in [
            ("e2e4", 40, 30, 20),
            ("d2d4", 50, 45, 25),
            ("a2a4", 1, 0, 1),
            ("e7e5", 9, 9, 9),
        ] {
            let packed = pack_move(uci.parse().unwrap());
            database
                .execute(
                    "INSERT INTO reply VALUES (?1, ?2, ?3, ?4, ?5, 2500)",
                    params![start, packed, white, draws, black],
                )
                .unwrap();
        }
        database
            .execute_batch(
                "INSERT INTO player VALUES (1, 'Carlsen, Magnus'), (2, 'Caruana, Fabiano');
                 INSERT INTO event VALUES (1, 'Candidates');",
            )
            .unwrap();
        database
            .execute(
                "INSERT INTO game VALUES (7, 1, 2, 2850, 2800, 1, 2026, 1, ?1)",
                [pack_moves(&line(&["e2e4", "e7e5"]).moves)],
            )
            .unwrap();
        database
            .execute(
                "INSERT INTO model VALUES (?1, ?2)",
                params![start, 7_u32.to_le_bytes()],
            )
            .unwrap();
        Book { database: Mutex::new(database) }
    }

    #[test]
    fn a_page_lists_popular_moves_first_and_leaves_out_impossible_ones() {
        let page = book().page(&line(&[])).unwrap();
        let moves: Vec<_> = page.replies.iter().map(|reply| reply.san.as_str()).collect();
        assert_eq!(moves, ["d4", "e4", "a4"]);
        assert_eq!(page.games, 120 + 90 + 2);
        assert_eq!(page.models[0].white, "Carlsen, Magnus");
        assert_eq!(page.models[0].outcome, Outcome::Draw);
        assert!(page.opening.is_none());
    }

    #[test]
    fn the_name_of_an_opening_stays_until_a_more_specific_one_fits() {
        let book = book();
        let name = |moves| book.opening_of(&line(moves)).unwrap().unwrap().name;
        assert_eq!(name(&["e2e4", "c7c5"]), "King's Pawn Game");
        assert_eq!(name(&["e2e4", "e7e5", "g1f3", "b8c6"]), "King's Knight Opening");
        // Reached by another order of moves.
        assert_eq!(name(&["g1f3", "e7e5", "e2e4"]), "King's Knight Opening");
        assert!(book.opening_of(&line(&["a2a4"])).unwrap().is_none());
    }

    #[test]
    fn openings_are_found_by_any_word_without_accents_or_by_code() {
        let book = book();
        let found = |text: &str| -> Vec<u32> {
            book.search(text, 10).unwrap().iter().map(|line| line.opening.id).collect()
        };
        assert_eq!(found(""), [1, 2, 3]);
        assert_eq!(found("grunfeld"), [3]);
        assert_eq!(found("kings knight"), [2]);
        assert_eq!(found("c40"), [2]);
        assert_eq!(found("sicilian"), [] as [u32; 0]);
        assert_eq!(book.search("", 1).unwrap().len(), 1);
        assert_eq!(book.search("c40", 1).unwrap()[0].san, ["e4", "e5", "Nf3"]);
    }

    #[test]
    fn rare_moves_are_not_theory() {
        let book = book();
        let board = Board::default();
        assert!(book.is_theory(&board, "e2e4").unwrap());
        assert!(!book.is_theory(&board, "a2a4").unwrap());
        assert!(!book.is_theory(&board, "h2h4").unwrap());
    }

    #[test]
    fn games_and_openings_can_be_replayed() {
        let book = book();
        assert_eq!(book.game(7).unwrap().moves, ["e2e4", "e7e5"]);
        assert_eq!(book.opening(2).unwrap().san, ["e4", "e5", "Nf3"]);
        assert!(book.game(8).is_err() && book.opening(9).is_err());
    }
}
