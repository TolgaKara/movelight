//! Builds `data/puzzles.db` and `data/book.db` from the open Lichess data.
//!
//! ```text
//! movelight-data-builder [--cache DIR] [--out DIR] [--keep-downloads]
//! ```
//!
//! The downloads take up 1 GB, so they are removed once they are no longer needed. See
//! THIRD_PARTY.md for the licences.

mod book;
mod download;
mod puzzles;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::Instant;
use std::{env, fs, thread};

use rusqlite::Connection;

type Result<T, E = Box<dyn Error + Send + Sync>> = std::result::Result<T, E>;

fn main() -> Result<()> {
    let mut cache = PathBuf::from(".cache");
    let mut out = PathBuf::from("data");
    let mut keep_downloads = false;
    let mut arguments = env::args().skip(1);
    while let Some(argument) = arguments.next() {
        let target = match argument.as_str() {
            "--cache" => &mut cache,
            "--out" => &mut out,
            "--keep-downloads" => {
                keep_downloads = true;
                continue;
            }
            other => return Err(format!("unknown argument {other}").into()),
        };
        *target = arguments.next().ok_or(format!("{argument} needs a folder"))?.into();
    }
    fs::create_dir_all(&out)?;

    let started = Instant::now();
    let sources = download::fetch_all(&cache)?;
    // The two files have nothing in common, so they are built at the same time.
    thread::scope(|scope| {
        let puzzles =
            scope.spawn(|| puzzles::build(&sources.puzzles, &out.join("puzzles.db")));
        book::build(&sources.openings, &sources.broadcasts, &out.join("book.db"))?;
        puzzles.join().map_err(|_| "building the puzzles failed")?
    })?;
    if !keep_downloads {
        sources.remove()?;
    }
    println!("Finished in {} seconds.", started.elapsed().as_secs());
    Ok(())
}

/// Creates a database next to `path` and moves it there once `fill` has succeeded, so
/// that an interrupted build never leaves half a file behind.
fn write_database(
    path: &Path,
    schema: &str,
    fill: impl FnOnce(&Connection) -> Result<()>,
) -> Result<()> {
    let unfinished = path.with_extension("unfinished");
    if unfinished.exists() {
        fs::remove_file(&unfinished)?;
    }
    let database = Connection::open(&unfinished)?;
    database.execute_batch(
        "PRAGMA page_size = 8192; PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF;",
    )?;
    database.execute_batch(schema)?;
    database.execute_batch("BEGIN")?;
    fill(&database)?;
    database.execute_batch("COMMIT; ANALYZE;")?;
    database.close().map_err(|(_, error)| error)?;
    fs::rename(&unfinished, path)?;
    let megabytes = fs::metadata(path)?.len() / 1_000_000;
    println!("Wrote {} ({megabytes} MB).", path.display());
    Ok(())
}
