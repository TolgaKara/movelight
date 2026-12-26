//! Where `pnpm setup:engine` and `pnpm setup:data` put their files.

#![allow(dead_code, reason = "each test file uses its own part of this")]

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn engine() -> PathBuf {
    std::fs::read_dir(root().join("src-tauri/binaries"))
        .expect("run `pnpm setup:engine` first")
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            let name = path.file_name().unwrap().to_string_lossy();
            name.starts_with("stockfish-") && !name.ends_with(".txt")
        })
        .expect("run `pnpm setup:engine` first")
}

pub fn data(name: &str) -> PathBuf {
    root().join("data").join(name)
}
