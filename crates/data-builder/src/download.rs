//! Fetches the source files and checks them.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use reqwest::blocking::Client;
use sha2::{Digest, Sha256};

use crate::Result;

const DATABASE: &str = "https://database.lichess.org";
const PUZZLES: &str = "lichess_db_puzzle.csv.zst";
/// Pinned, so that the same version of Movelight always knows the same openings.
const OPENINGS: &str = "https://raw.githubusercontent.com/lichess-org/chess-openings/48a8c0e733facfdc9a3723fe882e51ec28014074";
/// Lichess pays for this bandwidth, so only a few files are fetched at a time.
const CONNECTIONS: usize = 4;

pub struct Sources {
    pub puzzles: PathBuf,
    pub openings: Vec<PathBuf>,
    pub broadcasts: Vec<PathBuf>,
}

impl Sources {
    pub fn remove(self) -> Result<()> {
        for file in self.openings.iter().chain(&self.broadcasts).chain([&self.puzzles]) {
            fs::remove_file(file)?;
        }
        Ok(())
    }
}

pub fn fetch_all(cache: &Path) -> Result<Sources> {
    let client = Client::builder()
        .user_agent("chess-trainer-desktop/1.0")
        .timeout(None)
        .connect_timeout(Duration::from_secs(30))
        .build()?;
    fs::create_dir_all(cache.join("openings"))?;
    fs::create_dir_all(cache.join("broadcast"))?;

    let mut wanted = vec![Download {
        url: format!("{DATABASE}/{PUZZLES}"),
        path: cache.join(PUZZLES),
        sha256: None,
    }];
    let openings: Vec<_> = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|volume| Download {
            url: format!("{OPENINGS}/{volume}.tsv"),
            path: cache.join("openings").join(format!("{volume}.tsv")),
            sha256: None,
        })
        .collect();
    let broadcasts = broadcasts(&client, cache)?;

    let sources = Sources {
        puzzles: wanted[0].path.clone(),
        openings: openings.iter().map(|file| file.path.clone()).collect(),
        broadcasts: broadcasts.iter().map(|file| file.path.clone()).collect(),
    };
    wanted.extend(openings);
    wanted.extend(broadcasts);

    let queue = Mutex::new(wanted.into_iter());
    thread::scope(|scope| {
        let workers: Vec<_> = (0..CONNECTIONS)
            .map(|_| {
                scope.spawn(|| -> Result<()> {
                    loop {
                        let next = queue.lock().map_err(|_| "a download failed")?.next();
                        let Some(download) = next else { return Ok(()) };
                        download.fetch(&client)?;
                    }
                })
            })
            .collect();
        workers.into_iter().try_for_each(|worker| {
            worker.join().map_err(|_| "a download stopped unexpectedly")?
        })
    })?;
    Ok(sources)
}

/// One file for each month of official tournaments that Lichess has covered.
fn broadcasts(client: &Client, cache: &Path) -> Result<Vec<Download>> {
    let read = |name: &str| -> Result<String> {
        let url = format!("{DATABASE}/broadcast/{name}");
        Ok(client.get(url).send()?.error_for_status()?.text()?)
    };
    let sums: HashMap<String, String> = read("sha256sums.txt")?
        .lines()
        .filter_map(|line| line.split_once(char::is_whitespace))
        .map(|(sum, name)| (name.trim().to_owned(), sum.to_owned()))
        .collect();
    read("list.txt")?
        .lines()
        .map(|url| {
            let name = url.rsplit('/').next().unwrap_or_default();
            // The name becomes a path, so nothing unexpected may be in it.
            let expected =
                |char: char| char.is_ascii_alphanumeric() || "._-".contains(char);
            if !name.ends_with(".pgn.zst") || !name.chars().all(expected) {
                return Err(format!("unexpected file in the list: {url}").into());
            }
            Ok(Download {
                url: format!("{DATABASE}/broadcast/{name}"),
                path: cache.join("broadcast").join(name),
                sha256: Some(sums.get(name).ok_or("a checksum is missing")?.clone()),
            })
        })
        .collect()
}

struct Download {
    url: String,
    path: PathBuf,
    sha256: Option<String>,
}

impl Download {
    fn fetch(&self, client: &Client) -> Result<()> {
        if self.path.is_file() && self.is_intact(&self.path)? {
            return Ok(());
        }
        println!("Downloading {}", self.url);
        let unfinished = self.path.with_extension("part");
        let mut response = client.get(&self.url).send()?.error_for_status()?;
        let expected = response.content_length();
        let received = response.copy_to(&mut File::create(&unfinished)?)?;
        if expected.is_some_and(|length| length != received)
            || !self.is_intact(&unfinished)?
        {
            return Err(format!("{} arrived damaged, please try again", self.url).into());
        }
        fs::rename(unfinished, &self.path)?;
        Ok(())
    }

    fn is_intact(&self, path: &Path) -> Result<bool> {
        let Some(expected) = &self.sha256 else { return Ok(true) };
        let mut hasher = Sha256::new();
        io::copy(&mut BufReader::new(File::open(path)?), &mut hasher)?;
        Ok(format!("{:x}", hasher.finalize()) == *expected)
    }
}
