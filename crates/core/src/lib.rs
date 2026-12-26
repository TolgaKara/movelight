//! Everything Movelight knows about chess, without any user interface.
//!
//! The desktop application and the data builder both sit on top of this crate.

pub mod book;
pub mod bot;
pub mod coach;
pub mod engine;
mod error;
pub mod import;
mod lines;
pub mod mates;
pub mod packed;
pub mod pgn;
pub mod position;
pub mod puzzles;
pub mod review;
pub mod score;
pub mod store;
pub mod training;

pub use cozy_chess;
pub use error::{Error, Result};
