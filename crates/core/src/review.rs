//! Goes through a finished game and finds the moves that cost the most.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use cozy_chess::{Board, Color, GameStatus, Move};
use futures_util::future::try_join_all;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::engine::{Engine, Limit};
use crate::position::{self, Line};
use crate::score::{Score, for_color};
use crate::{Error, Result};

const LIMIT: Limit = Limit::Nodes(300_000);
const MAX_ENGINES: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Verdict {
    /// Strong players often play this move here.
    Book,
    Best,
    Good,
    Inaccuracy,
    Mistake,
    Blunder,
}

impl Verdict {
    /// Judges a move by how much it lowers the chances of the player who made it. The
    /// limits are the ones Lichess uses.
    pub fn new(is_best: bool, chances_before: f64, chances_after: f64) -> Self {
        match chances_before - chances_after {
            _ if is_best => Self::Best,
            loss if loss >= 15.0 => Self::Blunder,
            loss if loss >= 10.0 => Self::Mistake,
            loss if loss >= 5.0 => Self::Inaccuracy,
            _ => Self::Good,
        }
    }

    /// Names theory as such, unless the engine finds that it loses too much.
    pub fn with_theory(self, is_theory: bool) -> Self {
        if is_theory && !self.is_costly() { Self::Book } else { self }
    }

    /// Whether the move is worth practising again.
    pub fn is_costly(self) -> bool {
        matches!(self, Self::Mistake | Self::Blunder)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Review {
    pub start_chances: f64,
    pub moves: Vec<ReviewedMove>,
    pub white: Performance,
    pub black: Performance,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewedMove {
    pub uci: String,
    pub san: String,
    pub verdict: Verdict,
    /// White's chances after the move, from 0 to 100.
    pub white_chances: f64,
    /// Missing when the move ended the game.
    pub score: Option<Score>,
    pub best: String,
    /// The best move and what would have followed, for people.
    pub best_line: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Performance {
    /// From 0 to 100. Missing when the player made no move.
    pub accuracy: Option<f64>,
    pub inaccuracies: u16,
    pub mistakes: u16,
    pub blunders: u16,
}

struct Evaluation {
    score: Option<Score>,
    white_chances: f64,
    best: Option<(Move, Vec<String>)>,
}

/// White's chances in a position without legal moves, or nothing if play goes on.
pub fn final_chances(board: &Board) -> Option<f64> {
    match board.status() {
        GameStatus::Won if board.side_to_move() == Color::Black => Some(100.0),
        GameStatus::Won => Some(0.0),
        GameStatus::Drawn if position::legal_move_count(board) == 0 => Some(50.0),
        GameStatus::Drawn | GameStatus::Ongoing => None,
    }
}

/// Reviews a game with several engines at once. `is_theory` tells for a position and a
/// move whether strong players play it. `progress` receives the number of finished
/// positions and the number of all positions.
pub async fn review(
    engine: &Path,
    line: &Line,
    is_theory: impl Fn(&Board, &str) -> bool,
    progress: impl Fn(usize, usize),
) -> Result<Review> {
    let total = line.moves.len() + 1;
    let threads = std::thread::available_parallelism().map_or(2, usize::from);
    let engines = (threads / 2).clamp(1, MAX_ENGINES).min(total);
    let next = AtomicUsize::new(0);
    let finished = AtomicUsize::new(0);

    let work = async || -> Result<Vec<(usize, Evaluation)>> {
        let mut engine = Engine::start(engine).await?;
        engine.set_option("Hash", 64).await?;
        let mut evaluations = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            if index >= total {
                return Ok(evaluations);
            }
            let moves = line.moves[..index].to_vec();
            let start = line.start.clone();
            evaluations.push((index, evaluate(&mut engine, &Line { start, moves }).await?));
            progress(finished.fetch_add(1, Ordering::Relaxed) + 1, total);
        }
    };
    let mut evaluations: Vec<_> =
        try_join_all((0..engines).map(|_| work())).await?.into_iter().flatten().collect();
    evaluations.sort_unstable_by_key(|(index, _)| *index);
    let evaluations = evaluations.into_iter().map(|(_, evaluation)| evaluation).collect();
    Ok(summarise(line, evaluations, is_theory))
}

async fn evaluate(engine: &mut Engine, line: &Line) -> Result<Evaluation> {
    if let Some(white_chances) = final_chances(&line.last()) {
        return Ok(Evaluation { score: None, white_chances, best: None });
    }
    let answer = engine.search(line, LIMIT).await?;
    let thought = answer
        .thoughts
        .candidates
        .into_iter()
        .next()
        .ok_or_else(|| Error::Engine("it gave no score".into()))?;
    Ok(Evaluation {
        score: Some(thought.score),
        white_chances: thought.score.white_chances(),
        best: Some((answer.best, thought.moves)),
    })
}

fn summarise(
    line: &Line,
    evaluations: Vec<Evaluation>,
    is_theory: impl Fn(&Board, &str) -> bool,
) -> Review {
    let chances: Vec<f64> = evaluations.iter().map(|one| one.white_chances).collect();
    let start_color = line.start.side_to_move();
    let mut board = line.start.clone();
    let mut moves = Vec::with_capacity(line.moves.len());
    let mut in_book = true;
    for (&played, pair) in line.moves.iter().zip(evaluations.windows(2)) {
        let mover = board.side_to_move();
        let best = pair[0].best.as_ref();
        let uci = position::uci(&board, played);
        // Once a game has left the book, it does not return to it.
        in_book = in_book && is_theory(&board, &uci);
        let verdict = Verdict::new(
            best.is_some_and(|(best, _)| *best == played),
            for_color(pair[0].white_chances, mover),
            for_color(pair[1].white_chances, mover),
        )
        .with_theory(in_book);
        moves.push(ReviewedMove {
            uci,
            san: position::san(&board, played),
            verdict,
            white_chances: pair[1].white_chances,
            score: pair[1].score,
            best: best.map_or_else(String::new, |(best, _)| position::uci(&board, *best)),
            best_line: best
                .map_or_else(Vec::new, |(_, line)| position::san_line(&board, line)),
        });
        board.play_unchecked(played);
    }

    let accuracies = accuracies(&chances, start_color);
    let performance = |color: Color| {
        let first = usize::from(color != start_color);
        let count = |verdict| {
            let own = moves.iter().skip(first).step_by(2);
            own.filter(|one| one.verdict == verdict).count() as u16
        };
        Performance {
            accuracy: game_accuracy(accuracies.iter().skip(first).step_by(2).copied()),
            inaccuracies: count(Verdict::Inaccuracy),
            mistakes: count(Verdict::Mistake),
            blunders: count(Verdict::Blunder),
        }
    };
    Review {
        start_chances: chances[0],
        white: performance(Color::White),
        black: performance(Color::Black),
        moves,
    }
}

/// The accuracy of a move, from 0 to 100, as Lichess defines it
/// (<https://lichess.org/page/accuracy>).
fn move_accuracy(chances_before: f64, chances_after: f64) -> f64 {
    let loss = (chances_before - chances_after).max(0.0);
    (103.1668 * (-0.04354 * loss).exp() - 3.1669).clamp(0.0, 100.0)
}

/// The accuracy of every move and its weight. Moves count more when the game is tense,
/// which shows in how much the chances vary around them.
fn accuracies(chances: &[f64], start_color: Color) -> Vec<(f64, f64)> {
    let plies = chances.len().saturating_sub(1);
    let window = (plies / 10).clamp(2, 8).min(chances.len());
    (0..plies)
        .map(|ply| {
            let mover = if ply % 2 == 0 { start_color } else { !start_color };
            let accuracy = move_accuracy(
                for_color(chances[ply], mover),
                for_color(chances[ply + 1], mover),
            );
            let end = (ply + 2).max(window).min(chances.len());
            let weight = deviation(&chances[end - window..end]).clamp(0.5, 12.0);
            (accuracy, weight)
        })
        .collect()
}

fn deviation(values: &[f64]) -> f64 {
    let count = values.len() as f64;
    let mean = values.iter().sum::<f64>() / count;
    (values.iter().map(|value| (value - mean).powi(2)).sum::<f64>() / count).sqrt()
}

/// Halfway between the weighted mean and the harmonic mean, so that a single terrible
/// move is not hidden by many easy ones.
fn game_accuracy(moves: impl Iterator<Item = (f64, f64)> + Clone) -> Option<f64> {
    let count = moves.clone().count();
    if count == 0 {
        return None;
    }
    let weights: f64 = moves.clone().map(|(_, weight)| weight).sum();
    let weighted: f64 =
        moves.clone().map(|(accuracy, weight)| accuracy * weight).sum::<f64>() / weights;
    let harmonic =
        count as f64 / moves.map(|(accuracy, _)| 1.0 / accuracy.max(1.0)).sum::<f64>();
    Some((weighted + harmonic) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::position::{START_FEN, parse_fen};

    fn evaluation(centipawns: i32, best: &str) -> Evaluation {
        let score = Score::Cp(centipawns);
        Evaluation {
            score: Some(score),
            white_chances: score.white_chances(),
            best: Some((best.parse().unwrap(), vec![best.into()])),
        }
    }

    #[test]
    fn verdicts_depend_on_how_much_a_move_costs() {
        assert_eq!(Verdict::new(true, 80.0, 60.0), Verdict::Best);
        assert_eq!(Verdict::new(false, 50.0, 55.0), Verdict::Good);
        assert_eq!(Verdict::new(false, 50.0, 45.1), Verdict::Good);
        assert_eq!(Verdict::new(false, 50.0, 44.0), Verdict::Inaccuracy);
        assert_eq!(Verdict::new(false, 50.0, 39.0), Verdict::Mistake);
        assert_eq!(Verdict::new(false, 50.0, 30.0), Verdict::Blunder);
        assert!(Verdict::Mistake.is_costly() && !Verdict::Inaccuracy.is_costly());
    }

    #[test]
    fn the_end_of_the_game_needs_no_engine() {
        let mate = "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3";
        let stalemate = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1";
        assert_eq!(final_chances(&parse_fen(mate).unwrap()), Some(0.0));
        assert_eq!(final_chances(&parse_fen(stalemate).unwrap()), Some(50.0));
        assert_eq!(final_chances(&Board::default()), None);
    }

    #[test]
    fn each_side_is_charged_for_its_own_mistakes() {
        // White blunders with the second move, Black plays well throughout.
        let line = Line::parse(START_FEN, &["e2e4", "e7e5", "g2g4", "d7d5"]).unwrap();
        let review = summarise(
            &line,
            vec![
                evaluation(20, "e2e4"),
                evaluation(20, "c7c5"),
                evaluation(20, "g1f3"),
                evaluation(-400, "d7d5"),
                evaluation(-400, "f1g2"),
            ],
            |_, uci| uci == "e7e5" || uci == "g2g4",
        );
        assert_eq!(
            review.moves.iter().map(|one| one.verdict).collect::<Vec<_>>(),
            // The first move is unknown to the book, so the second is not theory either.
            [Verdict::Best, Verdict::Good, Verdict::Blunder, Verdict::Best]
        );
        assert_eq!((review.white.blunders, review.black.blunders), (1, 0));
        assert!(review.white.accuracy < review.black.accuracy);
        assert!(review.black.accuracy.unwrap() > 99.0);
        assert_eq!(review.moves[2].best, "g1f3");
        assert_eq!(review.moves[2].best_line, ["Nf3"]);
    }

    #[test]
    fn theory_is_named_until_the_game_leaves_the_book() {
        let line = Line::parse(START_FEN, &["e2e4", "e7e5", "f2f4", "e5f4"]).unwrap();
        let review = summarise(
            &line,
            [20, 20, -30, -30, -30].map(|value| evaluation(value, "a2a3")).into(),
            |_, uci| uci != "f2f4",
        );
        let verdicts: Vec<_> = review.moves.iter().map(|one| one.verdict).collect();
        assert_eq!(verdicts[..2], [Verdict::Book; 2]);
        assert!(!verdicts[2..].contains(&Verdict::Book));
        assert_eq!(Verdict::Blunder.with_theory(true), Verdict::Blunder);
    }

    #[test]
    fn accuracy_follows_the_published_curve() {
        assert!(move_accuracy(50.0, 50.0) > 99.9);
        assert!((move_accuracy(60.0, 50.0) - 63.6).abs() < 0.2);
        assert_eq!(move_accuracy(100.0, 0.0), 0.0);
        assert_eq!(move_accuracy(40.0, 70.0), move_accuracy(40.0, 40.0));
    }

    #[test]
    fn a_game_without_moves_has_no_accuracy() {
        let line = Line::parse(START_FEN, &[] as &[&str]).unwrap();
        let review = summarise(&line, vec![evaluation(20, "e2e4")], |_, _| true);
        assert_eq!(review.white.accuracy, None);
        assert!(review.moves.is_empty());
    }
}
