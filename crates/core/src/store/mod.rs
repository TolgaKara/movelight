//! What the player has done so far. It is kept in one file on their own computer.

mod games;
mod progress;

use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use self::games::{GameFilter, GameRecord, GameSummary, MistakeCard, OpeningResult};
pub use self::progress::{Answered, DayRating, DueCard, DueCount, EndingRecord, Progress};
use crate::Result;

/// Each entry brings the file from one version to the next. Never change an entry that
/// was released: files of players have already gone through it.
const MIGRATIONS: [&str; 1] = ["
    CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT, WITHOUT ROWID;

    CREATE TABLE attempt (
        id INTEGER PRIMARY KEY,
        puzzle INTEGER NOT NULL,
        puzzle_rating INTEGER NOT NULL,
        solved INTEGER NOT NULL,
        rating INTEGER NOT NULL,
        millis INTEGER NOT NULL,
        at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX attempt_puzzle ON attempt (puzzle);

    CREATE TABLE card (
        id INTEGER PRIMARY KEY,
        kind TEXT NOT NULL,
        subject TEXT NOT NULL,
        streak INTEGER NOT NULL,
        due INTEGER NOT NULL,
        UNIQUE (kind, subject)
    ) STRICT;
    CREATE INDEX card_due ON card (due);

    -- The days on which the player practised, in their own time zone.
    CREATE TABLE practice (day TEXT PRIMARY KEY) STRICT, WITHOUT ROWID;

    CREATE TABLE ending (
        id INTEGER PRIMARY KEY,
        ending TEXT NOT NULL,
        won INTEGER NOT NULL,
        moves INTEGER NOT NULL,
        at INTEGER NOT NULL
    ) STRICT;

    CREATE TABLE game (
        id INTEGER PRIMARY KEY,
        site TEXT NOT NULL,
        site_id TEXT NOT NULL,
        url TEXT NOT NULL,
        played_at INTEGER NOT NULL,
        player TEXT NOT NULL,
        side TEXT NOT NULL,
        opponent TEXT NOT NULL,
        rating INTEGER,
        opponent_rating INTEGER,
        result TEXT NOT NULL,
        ending TEXT NOT NULL,
        speed TEXT NOT NULL,
        opening TEXT NOT NULL,
        moves BLOB NOT NULL,
        UNIQUE (site, site_id)
    ) STRICT;
    CREATE INDEX game_played ON game (played_at);

    CREATE TABLE review (
        game INTEGER PRIMARY KEY REFERENCES game ON DELETE CASCADE,
        accuracy REAL,
        review TEXT NOT NULL
    ) STRICT;

    CREATE TABLE mistake (
        id INTEGER PRIMARY KEY,
        game INTEGER NOT NULL REFERENCES game ON DELETE CASCADE,
        ply INTEGER NOT NULL,
        UNIQUE (game, ply)
    ) STRICT;
"];

/// How much help the player gets during a game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Guidance {
    /// The best move is always shown.
    #[default]
    Always,
    /// Only after asking for it.
    OnRequest,
    /// Only a verdict after each move.
    Never,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Settings {
    /// Set once the player has said how strong they are.
    pub start_rating: Option<u16>,
    pub level: u8,
    pub guidance: Guidance,
    /// How many good moves to show at the same time.
    pub choices: u8,
    pub sound: bool,
    pub appearance: Appearance,
    pub lichess_name: String,
    pub chesscom_name: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            start_rating: None,
            level: 4,
            guidance: Guidance::default(),
            choices: 1,
            sound: true,
            appearance: Appearance::default(),
            lichess_name: String::new(),
            chesscom_name: String::new(),
        }
    }
}

pub struct Store {
    database: Mutex<Connection>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let database = Connection::open(path)?;
        database.pragma_update(None, "journal_mode", "WAL")?;
        Self::prepare(database)
    }

    /// Forgets everything when it is closed.
    pub fn in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut database: Connection) -> Result<Self> {
        database.pragma_update(None, "foreign_keys", true)?;
        let version: usize =
            database.pragma_query_value(None, "user_version", |row| row.get(0))?;
        for (index, migration) in MIGRATIONS.iter().enumerate().skip(version) {
            let change = database.transaction()?;
            change.execute_batch(migration)?;
            change.pragma_update(None, "user_version", index + 1)?;
            change.commit()?;
        }
        Ok(Self { database: Mutex::new(database) })
    }

    fn database(&self) -> MutexGuard<'_, Connection> {
        // Every change is one transaction, so a crash in between leaves nothing half done.
        self.database.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn settings(&self) -> Result<Settings> {
        let saved: Option<String> = self
            .database()
            .query_row("SELECT value FROM setting WHERE key = 'settings'", [], |row| {
                row.get(0)
            })
            .optional()?;
        match saved {
            Some(json) => Ok(serde_json::from_str(&json)?),
            None => Ok(Settings::default()),
        }
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        let json = serde_json::to_string(settings)?;
        self.database()
            .execute("INSERT OR REPLACE INTO setting VALUES ('settings', ?1)", [json])?;
        Ok(())
    }
}

/// The current time in seconds since 1970.
pub fn now() -> i64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_kept_and_start_with_defaults() {
        let store = Store::in_memory().unwrap();
        assert_eq!(store.settings().unwrap(), Settings::default());
        let changed =
            Settings { level: 7, start_rating: Some(1400), ..Settings::default() };
        store.save_settings(&changed).unwrap();
        assert_eq!(store.settings().unwrap(), changed);
    }

    #[test]
    fn settings_of_an_older_version_get_defaults_for_what_is_new() {
        let store = Store::in_memory().unwrap();
        store
            .database()
            .execute(
                "INSERT INTO setting VALUES ('settings', '{\"level\": 9, \"gone\": 1}')",
                [],
            )
            .unwrap();
        assert_eq!(store.settings().unwrap(), Settings { level: 9, ..Settings::default() });
    }

    #[test]
    fn opening_the_same_file_twice_keeps_what_is_in_it() {
        let folder = std::env::temp_dir().join(format!("movelight-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("progress.db");
        let settings = Settings { sound: false, ..Settings::default() };
        Store::open(&path).unwrap().save_settings(&settings).unwrap();
        let reopened = Store::open(&path).unwrap();
        assert_eq!(reopened.settings().unwrap(), settings);
        drop(reopened);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
