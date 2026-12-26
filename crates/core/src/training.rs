//! How training adapts to the player: the tactics rating and the timing of repetitions.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

const MINUTE: i64 = 60;
const DAY: i64 = 24 * 60 * MINUTE;

/// The rating after a puzzle, by the Elo formula. The first answers count more, so that
/// a wrong starting value is corrected quickly.
pub fn new_rating(rating: u16, puzzle: u16, solved: bool, answered_before: u32) -> u16 {
    let step = match answered_before {
        0..10 => 60.0,
        10..30 => 40.0,
        30..80 => 24.0,
        _ => 16.0,
    };
    let difference = f64::from(puzzle) - f64::from(rating);
    let expected = 1.0 / (1.0 + 10_f64.powf(difference / 400.0));
    let change = step * (f64::from(u8::from(solved)) - expected);
    (f64::from(rating) + change).round().clamp(400.0, 3200.0) as u16
}

/// What can come up again for repetition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum CardKind {
    /// A puzzle that was not solved.
    Puzzle,
    /// A position from one of the player's own games in which they went wrong.
    Mistake,
    /// An opening line that the player has practised.
    Opening,
}

impl CardKind {
    pub const ALL: [Self; 3] = [Self::Puzzle, Self::Mistake, Self::Opening];

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Puzzle => "puzzle",
            Self::Mistake => "mistake",
            Self::Opening => "opening",
        }
    }
}

/// When something should be repeated. Each success makes the pause longer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Schedule {
    /// How often in a row it was answered correctly.
    pub streak: u32,
    /// In seconds since 1970.
    pub due: i64,
}

impl Schedule {
    pub fn first(correct: bool, now: i64) -> Self {
        Self { streak: 0, due: now }.next(correct, now)
    }

    pub fn next(self, correct: bool, now: i64) -> Self {
        if !correct {
            return Self { streak: 0, due: now + 10 * MINUTE };
        }
        let days = match self.streak {
            0 => 1,
            1 => 3,
            2 => 7,
            3 => 16,
            4 => 35,
            5 => 80,
            _ => 180,
        };
        Self { streak: self.streak + 1, due: now + days * DAY }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harder_puzzles_earn_more_and_cost_less() {
        let gain = |puzzle| new_rating(1500, puzzle, true, 100) - 1500;
        let cost = |puzzle| 1500 - new_rating(1500, puzzle, false, 100);
        assert!(gain(1800) > gain(1500) && gain(1500) > gain(1200));
        assert!(cost(1800) < cost(1500) && cost(1500) < cost(1200));
        assert_eq!(gain(1500), 8);
    }

    #[test]
    fn early_answers_move_the_rating_faster() {
        assert_eq!(new_rating(1200, 1200, true, 0), 1230);
        assert_eq!(new_rating(1200, 1200, true, 500), 1208);
    }

    #[test]
    fn the_rating_stays_within_bounds() {
        assert_eq!(new_rating(400, 400, false, 0), 400);
        assert_eq!(new_rating(3200, 3200, true, 0), 3200);
    }

    #[test]
    fn pauses_grow_with_every_success_and_start_over_after_a_failure() {
        let mut schedule = Schedule::first(false, 0);
        assert_eq!(schedule, Schedule { streak: 0, due: 600 });
        let mut pause = 0;
        for _ in 0..8 {
            let now = schedule.due;
            schedule = schedule.next(true, now);
            assert!(schedule.due - now >= pause);
            pause = schedule.due - now;
        }
        assert_eq!(pause, 180 * DAY);
        assert_eq!(schedule.next(false, 0).streak, 0);
    }
}
