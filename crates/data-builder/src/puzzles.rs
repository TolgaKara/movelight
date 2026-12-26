//! Turns the Lichess puzzle list into `puzzles.db`.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::mpsc::sync_channel;
use std::sync::{Arc, Mutex};
use std::thread;

use csv::StringRecord;
use movelight_core::packed::{pack_board, pack_moves, puzzle_number};
use movelight_core::position::Line;
use movelight_core::puzzles::{EVERYTHING, SCHEMA, SHELF_WIDTH, VERSION};
use rusqlite::params;

use crate::{Result, write_database};

/// Lichess players vote on puzzles, from -100 to 100. Below this mark there are many
/// puzzles with unclear solutions.
const MIN_POPULARITY: i32 = 85;
/// With fewer attempts, the rating of a puzzle is a guess.
const MIN_PLAYS: u32 = 100;
const BATCH: usize = 20_000;

/// Themes that say nothing about what to practise.
const IGNORED: [&str; 10] = [
    "advantage",
    "crushing",
    "equality",
    "long",
    "master",
    "masterVsMaster",
    "oneMove",
    "short",
    "superGM",
    "veryLong",
];

struct Packed {
    number: u32,
    rating: u16,
    themes: Vec<String>,
    position: Vec<u8>,
    moves: Vec<u8>,
}

pub fn build(source: &Path, target: &Path) -> Result<()> {
    let mut puzzles = read(source)?;
    // In this order the database is written front to back and stays compact.
    puzzles.sort_unstable_by_key(|puzzle| puzzle.number);
    puzzles.dedup_by_key(|puzzle| puzzle.number);
    println!("Kept {} puzzles.", puzzles.len());

    let mut counts: HashMap<&str, u32> = HashMap::new();
    for theme in puzzles.iter().flat_map(|puzzle| &puzzle.themes) {
        *counts.entry(theme).or_default() += 1;
    }
    let mut themes: Vec<_> = counts.into_iter().collect();
    themes.sort_unstable_by_key(|&(key, count)| (std::cmp::Reverse(count), key));
    themes.insert(0, (EVERYTHING, u32::try_from(puzzles.len())?));
    let ids: HashMap<&str, u8> = themes
        .iter()
        .enumerate()
        .map(|(id, (key, _))| Ok((*key, u8::try_from(id)?)))
        .collect::<Result<_>>()?;

    write_database(target, SCHEMA, |database| {
        database.execute("INSERT INTO meta VALUES ('version', ?1)", [VERSION])?;
        for (key, count) in &themes {
            database.execute(
                "INSERT INTO theme VALUES (?1, ?2, ?3)",
                params![ids[key], key, count],
            )?;
        }
        let mut shelves: BTreeMap<(u8, u16), Vec<u8>> = BTreeMap::new();
        let mut insert =
            database.prepare("INSERT INTO puzzle VALUES (?1, ?2, ?3, ?4, ?5)")?;
        for puzzle in &puzzles {
            let themes: Vec<u8> =
                puzzle.themes.iter().map(|key| ids[key.as_str()]).collect();
            let shelf = puzzle.rating - puzzle.rating % SHELF_WIDTH;
            for theme in themes.iter().copied().chain([ids[EVERYTHING]]) {
                shelves
                    .entry((theme, shelf))
                    .or_default()
                    .extend(puzzle.number.to_le_bytes());
            }
            insert.execute(params![
                puzzle.number,
                puzzle.rating,
                themes,
                puzzle.position,
                puzzle.moves
            ])?;
        }
        let mut insert = database.prepare("INSERT INTO shelf VALUES (?1, ?2, ?3)")?;
        for ((theme, rating), numbers) in shelves {
            insert.execute(params![theme, rating, numbers])?;
        }
        Ok(())
    })
}

/// Reads and checks the list on all processors.
fn read(source: &Path) -> Result<Vec<Packed>> {
    let input = zstd::Decoder::with_buffer(BufReader::new(File::open(source)?))?;
    let mut input = csv::Reader::from_reader(input);
    let columns = Columns::find(input.headers()?)?;
    let workers = thread::available_parallelism().map_or(4, usize::from);
    let (batches, inbox) = sync_channel::<Vec<StringRecord>>(workers);
    let inbox = Arc::new(Mutex::new(inbox));

    thread::scope(|scope| {
        let packers: Vec<_> = (0..workers)
            .map(|_| {
                let inbox = Arc::clone(&inbox);
                scope.spawn(move || -> Result<Vec<Packed>> {
                    let mut packed = Vec::new();
                    loop {
                        let batch = inbox.lock().map_err(|_| "a worker failed")?.recv();
                        let Ok(batch) = batch else { return Ok(packed) };
                        for record in &batch {
                            packed.extend(columns.pack(record)?);
                        }
                    }
                })
            })
            .collect();

        // Without this, the workers would wait for batches after a failure here.
        let feed = || -> Result<()> {
            let batches = batches;
            let mut batch = Vec::with_capacity(BATCH);
            for record in input.records() {
                batch.push(record?);
                if batch.len() == BATCH {
                    batches
                        .send(std::mem::replace(&mut batch, Vec::with_capacity(BATCH)))?;
                }
            }
            batches.send(batch)?;
            Ok(())
        };
        let fed = feed();
        let mut puzzles = Vec::new();
        for packer in packers {
            puzzles.extend(packer.join().map_err(|_| "a worker stopped unexpectedly")??);
        }
        fed?;
        Ok(puzzles)
    })
}

/// Where to find each value. Lichess adds columns from time to time.
#[derive(Clone, Copy)]
struct Columns {
    name: usize,
    fen: usize,
    moves: usize,
    rating: usize,
    popularity: usize,
    plays: usize,
    themes: usize,
}

impl Columns {
    fn find(headers: &StringRecord) -> Result<Self> {
        let find = |name: &str| {
            headers
                .iter()
                .position(|header| header == name)
                .ok_or(format!("the puzzle list has no column {name}"))
        };
        Ok(Self {
            name: find("PuzzleId")?,
            fen: find("FEN")?,
            moves: find("Moves")?,
            rating: find("Rating")?,
            popularity: find("Popularity")?,
            plays: find("NbPlays")?,
            themes: find("Themes")?,
        })
    }

    /// Returns nothing for puzzles that are not good enough.
    fn pack(&self, record: &StringRecord) -> Result<Option<Packed>> {
        if record[self.popularity].parse::<i32>()? < MIN_POPULARITY
            || record[self.plays].parse::<u32>()? < MIN_PLAYS
        {
            return Ok(None);
        }
        let name = &record[self.name];
        let moves: Vec<_> = record[self.moves].split(' ').collect();
        let line = Line::parse(&record[self.fen], &moves)
            .map_err(|error| format!("puzzle {name}: {error}"))?;
        Ok(Some(Packed {
            number: puzzle_number(name).ok_or(format!("unexpected puzzle name {name}"))?,
            rating: record[self.rating].parse()?,
            themes: record[self.themes]
                .split_whitespace()
                .filter(|theme| !IGNORED.contains(theme))
                .map(str::to_owned)
                .collect(),
            position: pack_board(&line.start),
            moves: pack_moves(&line.moves),
        }))
    }
}
