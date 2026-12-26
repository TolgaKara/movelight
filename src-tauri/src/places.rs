//! Where the application finds and keeps its files.

use std::path::PathBuf;

use tauri::{AppHandle, Manager, Runtime};

pub struct Places {
    pub engine: PathBuf,
    /// The folder with `puzzles.db` and `book.db`.
    pub data: PathBuf,
    pub progress: PathBuf,
}

impl Places {
    pub fn of<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Self> {
        let folder = app.path().app_data_dir()?;
        std::fs::create_dir_all(&folder)?;
        // Practice during development should not end up in the real progress.
        let name = if cfg!(debug_assertions) { "development.db" } else { "progress.db" };
        let progress = folder.join(name);
        if cfg!(debug_assertions) {
            let Self { engine, data, .. } = Self::in_repository();
            return Ok(Self { engine, data, progress });
        }
        // Tauri puts the engine next to the application itself.
        let program = tauri::process::current_binary(&app.env())?;
        let engine =
            program.with_file_name(format!("stockfish{}", std::env::consts::EXE_SUFFIX));
        Ok(Self { engine, data: app.path().resource_dir()?.join("data"), progress })
    }

    /// Where `pnpm setup:engine` and `pnpm setup:data` put their files.
    pub fn in_repository() -> Self {
        let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let target = tauri::utils::platform::target_triple().unwrap_or_default();
        let name = format!("stockfish-{target}{}", std::env::consts::EXE_SUFFIX);
        Self {
            engine: here.join("binaries").join(name),
            data: here.join("../data"),
            progress: here.join("../.cache/progress.db"),
        }
    }
}
