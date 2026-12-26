//! Turns opening names and tournament games into `book.db`.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;

use movelight_core::book::{Outcome, SCHEMA, VERSION};
use movelight_core::cozy_chess::{Board, Move};
use movelight_core::packed::{pack_move, pack_moves};
use movelight_core::pgn::{Game, Reader};
use movelight_core::position::book_key;
use rusqlite::{Connection, params};

use crate::{Result, write_database};

/// Both players need at least this rating, which is about master strength.
const MIN_RATING: u16 = 2200;
const MIN_PLIES: usize = 10;
/// Openings are followed for eighteen moves by each side.
const BOOK_PLIES: usize = 36;
/// Positions with fewer games say more about chance than about chess.
const MIN_GAMES: usize = 3;
const MODELS: usize = 4;
/// The championship of the engines. People learn more from people.
const ENGINE_EVENT: &str = "TCEC";
/// Nobody has reached this rating over the board. Higher numbers come from online
/// blitz, where ratings are inflated, so they say little about the quality of a game.
const MAX_REAL_RATING: u16 = 2900;
const ONLINE_STRENGTH: u16 = 2600;

struct Master {
    white: String,
    black: String,
    white_rating: u16,
    black_rating: u16,
    outcome: Outcome,
    year: u16,
    event: String,
    moves: Vec<Move>,
}

/// One move from one game, on its way into the book.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Step {
    position: i64,
    mv: u16,
    /// Games are numbered from the strongest players to the weakest.
    game: u32,
}

pub fn build(openings: &[PathBuf], broadcasts: &[PathBuf], target: &Path) -> Result<()> {
    let games = read_games(broadcasts)?;
    println!("Kept {} tournament games.", games.len());

    let mut steps = Vec::with_capacity(games.len() * BOOK_PLIES);
    for (game, master) in games.iter().enumerate() {
        let game = u32::try_from(game)?;
        let mut board = Board::default();
        let mut visited = HashSet::with_capacity(BOOK_PLIES);
        for &mv in master.moves.iter().take(BOOK_PLIES) {
            let position = book_key(&board);
            // A game that repeats a position still counts as one game.
            if visited.insert(position) {
                steps.push(Step { position, mv: pack_move(mv), game });
            }
            board.play_unchecked(mv);
        }
    }
    steps.sort_unstable();

    write_database(target, SCHEMA, |database| {
        database.execute("INSERT INTO meta VALUES ('version', ?1)", [VERSION])?;
        database.execute(
            "INSERT INTO meta VALUES ('start', ?1)",
            [book_key(&Board::default())],
        )?;
        let popularity = write_positions(database, &steps, &games)?;
        write_openings(database, openings, &popularity)?;
        write_games(database, &games)
    })
}

fn read_games(files: &[PathBuf]) -> Result<Vec<Master>> {
    let queue = Mutex::new(files.iter());
    let workers = thread::available_parallelism().map_or(4, usize::from);
    let mut games = thread::scope(|scope| {
        let readers: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| -> Result<Vec<Master>> {
                    let mut games = Vec::new();
                    loop {
                        let next = queue.lock().map_err(|_| "a worker failed")?.next();
                        let Some(file) = next else { return Ok(games) };
                        let input = BufReader::new(File::open(file)?);
                        let input = BufReader::new(zstd::Decoder::with_buffer(input)?);
                        for game in Reader::new(input) {
                            games.extend(master(&game?));
                        }
                    }
                })
            })
            .collect();
        let mut games = Vec::new();
        for reader in readers {
            games.extend(reader.join().map_err(|_| "a worker stopped unexpectedly")??);
        }
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(games)
    })?;

    games.sort_by(|a, b| {
        let strength = |game: &Master| -> u16 {
            [game.white_rating, game.black_rating]
                .map(|elo| if elo > MAX_REAL_RATING { ONLINE_STRENGTH } else { elo })
                .iter()
                .sum()
        };
        strength(b).cmp(&strength(a)).then_with(|| b.year.cmp(&a.year)).then_with(|| {
            (&a.white, &a.black, &a.event).cmp(&(&b.white, &b.black, &b.event))
        })
    });
    // The same tournament is sometimes covered twice.
    let mut seen = HashSet::new();
    games.retain(|game| {
        seen.insert((pack_moves(&game.moves), game.white.clone(), game.black.clone()))
    });
    Ok(games)
}

/// Returns nothing for games of engines and for games that are too weak, too short,
/// unfinished or damaged.
fn master(game: &Game) -> Option<Master> {
    let rating = |tag| game.tag(tag)?.parse::<u16>().ok().filter(|elo| *elo >= MIN_RATING);
    let white_rating = rating("WhiteElo")?;
    let black_rating = rating("BlackElo")?;
    let event = game.tag("Event").unwrap_or_default().trim();
    if !game.is_standard() || event.contains(ENGINE_EVENT) {
        return None;
    }
    let outcome = Outcome::parse(game.tag("Result")?)?;
    let moves = game.play().ok()?.moves;
    (moves.len() >= MIN_PLIES).then_some(Master {
        white: game.tag("White")?.trim().to_owned(),
        black: game.tag("Black")?.trim().to_owned(),
        white_rating,
        black_rating,
        outcome,
        year: game
            .tag("Date")
            .or(game.tag("UTCDate"))
            .and_then(|date| date.get(..4)?.parse().ok())
            .unwrap_or_default(),
        event: event.to_owned(),
        moves,
    })
}

/// Counts what was played in each position. Returns the number of games by position.
fn write_positions(
    database: &Connection,
    steps: &[Step],
    games: &[Master],
) -> Result<HashMap<i64, usize>> {
    let mut reply =
        database.prepare("INSERT INTO reply VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?;
    let mut model = database.prepare("INSERT INTO model VALUES (?1, ?2)")?;
    let mut popularity = HashMap::new();
    for position in steps.chunk_by(|a, b| a.position == b.position) {
        if position.len() < MIN_GAMES {
            continue;
        }
        let key = position[0].position;
        popularity.insert(key, position.len());
        for played in position.chunk_by(|a, b| a.mv == b.mv) {
            let mut results = [0_u32; 3];
            let mut ratings = 0;
            for step in played {
                let game = &games[step.game as usize];
                results[usize::from(game.outcome.code())] += 1;
                // The side to move is known from the move number, but both players of a
                // game are close in strength, so their average serves as well.
                ratings += usize::from(game.white_rating + game.black_rating) / 2;
            }
            let [white, draws, black] = results;
            let rating = ratings / played.len();
            reply.execute(params![key, played[0].mv, white, draws, black, rating])?;
        }
        let list: Vec<u8> = models(position, games)
            .iter()
            .flat_map(|game| (game + 1).to_le_bytes())
            .collect();
        model.execute(params![key, list])?;
    }
    println!("Kept {} positions.", popularity.len());
    Ok(popularity)
}

/// Chooses the games that are worth replaying. A game with a winner teaches more than a
/// draw, and after that the strength of the players counts. No pair appears twice.
fn models(position: &[Step], games: &[Master]) -> Vec<u32> {
    let mut chosen: Vec<u32> = position.iter().map(|step| step.game).collect();
    chosen.sort_unstable_by_key(|&game| {
        (games[game as usize].outcome == Outcome::Draw, game)
    });
    let mut pairs = HashSet::new();
    chosen.retain(|&game| {
        let Master { white, black, .. } = &games[game as usize];
        pairs.len() < MODELS && pairs.insert((white.min(black), white.max(black)))
    });
    chosen
}

fn write_openings(
    database: &Connection,
    files: &[PathBuf],
    popularity: &HashMap<i64, usize>,
) -> Result<()> {
    let mut insert = database.prepare(
        "INSERT INTO opening (eco, name, position, moves, games) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    let mut count = 0;
    for file in files {
        for line in fs::read_to_string(file)?.lines().skip(1) {
            let mut fields = line.split('\t');
            let (Some(eco), Some(name), Some(pgn)) =
                (fields.next(), fields.next(), fields.next())
            else {
                return Err(format!("unexpected line in {}: {line}", file.display()).into());
            };
            let played = Game::parse(pgn).ok_or("an opening has no moves")?.play()?;
            let mut board = Board::default();
            for &mv in &played.moves {
                board.play_unchecked(mv);
            }
            let position = book_key(&board);
            let games = popularity.get(&position).copied().unwrap_or_default();
            insert.execute(params![
                eco,
                name,
                position,
                pack_moves(&played.moves),
                games
            ])?;
            count += 1;
        }
    }
    println!("Kept {count} openings.");
    Ok(())
}

fn write_games(database: &Connection, games: &[Master]) -> Result<()> {
    let mut players = Names::new("player");
    let mut events = Names::new("event");
    let mut insert = database.prepare(
        "INSERT INTO game (white, black, white_rating, black_rating, result, year, event, moves)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?;
    // The first game gets the number 1, as `write_positions` expects.
    for game in games {
        insert.execute(params![
            players.id(database, &game.white)?,
            players.id(database, &game.black)?,
            game.white_rating,
            game.black_rating,
            game.outcome.code(),
            game.year,
            events.id(database, &game.event)?,
            pack_moves(&game.moves),
        ])?;
    }
    Ok(())
}

/// Stores each name once and hands out its number.
struct Names<'a> {
    insert: String,
    ids: HashMap<&'a str, i64>,
}

impl<'a> Names<'a> {
    fn new(table: &str) -> Self {
        Self {
            insert: format!("INSERT INTO {table} (name) VALUES (?1)"),
            ids: HashMap::new(),
        }
    }

    fn id(&mut self, database: &Connection, name: &'a str) -> Result<i64> {
        if let Some(&id) = self.ids.get(name) {
            return Ok(id);
        }
        database.prepare_cached(&self.insert)?.execute([name])?;
        let id = database.last_insert_rowid();
        self.ids.insert(name, id);
        Ok(id)
    }
}
