//! Engine scores and what they mean for the chance of winning.

use cozy_chess::Color;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// An engine score from White's point of view.
///
/// `Cp` counts hundredths of a pawn. `Mate` counts moves until checkmate: positive
/// when White gives it, negative when Black does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
#[ts(export)]
pub enum Score {
    Cp(i32),
    Mate(i32),
}

/// Beyond ten pawns a position is simply won, so scores are cut off there.
const CEILING: i32 = 1000;

impl Score {
    /// Engines report scores for the side to move.
    pub fn for_white(self, side_to_move: Color) -> Self {
        match (side_to_move, self) {
            (Color::White, score) => score,
            (Color::Black, Self::Cp(value)) => Self::Cp(-value),
            (Color::Black, Self::Mate(moves)) => Self::Mate(-moves),
        }
    }

    /// White's expected share of the points, from 0 to 100. This is the curve that
    /// Lichess fitted to real games (<https://lichess.org/page/accuracy>).
    pub fn white_chances(self) -> f64 {
        let centipawns = match self {
            Self::Cp(value) => value.clamp(-CEILING, CEILING),
            Self::Mate(moves) => CEILING * moves.signum(),
        };
        100.0 / (1.0 + (-0.003_682_08 * f64::from(centipawns)).exp())
    }

    pub fn chances(self, color: Color) -> f64 {
        for_color(self.white_chances(), color)
    }
}

/// Turns White's chances into the chances of `color`, and the other way round.
pub fn for_color(white_chances: f64, color: Color) -> f64 {
    match color {
        Color::White => white_chances,
        Color::Black => 100.0 - white_chances,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_equal_position_is_worth_half_a_point_to_both() {
        for color in [Color::White, Color::Black] {
            assert!((Score::Cp(0).chances(color) - 50.0).abs() < 1e-9);
        }
    }

    #[test]
    fn chances_grow_with_the_score_and_stay_within_bounds() {
        let scores = [
            Score::Mate(-1),
            Score::Cp(-300),
            Score::Cp(0),
            Score::Cp(100),
            Score::Cp(300),
            Score::Mate(4),
        ];
        let chances = scores.map(Score::white_chances);
        assert!(chances.is_sorted());
        assert!((chances[3] - 59.1).abs() < 0.1, "{}", chances[3]);
        assert!(chances[0] > 0.0 && chances[5] < 100.0);
        assert_eq!(Score::Mate(4).white_chances(), Score::Cp(5000).white_chances());
    }

    #[test]
    fn scores_for_black_are_turned_around() {
        assert_eq!(Score::Cp(35).for_white(Color::Black), Score::Cp(-35));
        assert_eq!(Score::Mate(-2).for_white(Color::Black), Score::Mate(2));
        assert_eq!(Score::Mate(-2).for_white(Color::White), Score::Mate(-2));
    }

    #[test]
    fn scores_have_the_shape_the_interface_expects() {
        let json = serde_json::to_string(&[Score::Cp(-12), Score::Mate(3)]).unwrap();
        assert_eq!(json, r#"[{"kind":"cp","value":-12},{"kind":"mate","value":3}]"#);
    }
}
