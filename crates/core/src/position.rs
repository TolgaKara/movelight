//! Positions and moves in the notations that people, engines and websites use.

use cozy_chess::util::{
    display_san_move, display_uci_move, parse_san_move, parse_uci_move,
};
use cozy_chess::{Board, Color, GameStatus, Move};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Error, Result};

pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// A colour in the form that the interface and the saved files use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Side {
    White,
    Black,
}

impl From<Color> for Side {
    fn from(color: Color) -> Self {
        match color {
            Color::White => Self::White,
            Color::Black => Self::Black,
        }
    }
}

impl From<Side> for Color {
    fn from(side: Side) -> Self {
        match side {
            Side::White => Self::White,
            Side::Black => Self::Black,
        }
    }
}

pub fn parse_fen(fen: &str) -> Result<Board> {
    fen.parse::<Board>().map_err(|error| Error::Position(format!("{error} ({fen})")))
}

/// Reads a move such as `e2e4`, `e1g1` or `a7a8q` and checks that it is legal.
/// Castling may also be written king to rook (`e1h1`), as the Lichess Bot API does.
pub fn parse_uci(board: &Board, uci: &str) -> Result<Move> {
    parse_uci_move(board, uci)
        .ok()
        .filter(|mv| board.is_legal(*mv))
        .ok_or_else(|| Error::IllegalMove(uci.to_owned()))
}

pub fn parse_san(board: &Board, san: &str) -> Result<Move> {
    parse_san_move(board, san).map_err(|_| Error::IllegalMove(san.to_owned()))
}

/// The move the way engines write it: castling is `e1g1`.
pub fn uci(board: &Board, mv: Move) -> String {
    display_uci_move(board, mv).to_string()
}

/// The move the way people write it: `Nf3`, `exd5`, `O-O`, `Qh7#`. It must be legal.
pub fn san(board: &Board, mv: Move) -> String {
    display_san_move(board, mv).to_string()
}

/// Identifies a position in the opening book. It ignores en passant rights, so that
/// the same position reached by different move orders is counted once.
pub fn book_key(board: &Board) -> i64 {
    board.hash_without_ep().cast_signed()
}

pub fn legal_move_count(board: &Board) -> usize {
    let mut count = 0;
    board.generate_moves(|moves| {
        count += moves.len();
        false
    });
    count
}

/// The winner, if the position is checkmate.
pub fn checkmate_winner(board: &Board) -> Option<Color> {
    (board.status() == GameStatus::Won).then(|| !board.side_to_move())
}

/// A starting position and the moves played from it.
#[derive(Clone, Debug)]
pub struct Line {
    pub start: Board,
    pub moves: Vec<Move>,
}

impl Line {
    pub fn parse<S: AsRef<str>>(start_fen: &str, uci_moves: &[S]) -> Result<Self> {
        let start = parse_fen(start_fen)?;
        let mut board = start.clone();
        let mut moves = Vec::with_capacity(uci_moves.len());
        for uci in uci_moves {
            let mv = parse_uci(&board, uci.as_ref())?;
            board.play_unchecked(mv);
            moves.push(mv);
        }
        Ok(Self { start, moves })
    }

    /// Every position of the line, from the starting position to the last one.
    pub fn positions(&self) -> Vec<Board> {
        let mut board = self.start.clone();
        let mut positions = Vec::with_capacity(self.moves.len() + 1);
        positions.push(board.clone());
        for &mv in &self.moves {
            board.play_unchecked(mv);
            positions.push(board.clone());
        }
        positions
    }

    pub fn last(&self) -> Board {
        let mut board = self.start.clone();
        for &mv in &self.moves {
            board.play_unchecked(mv);
        }
        board
    }
}

/// Follows moves in engine notation from `board` and writes them for people. It stops
/// at the first move that does not fit, because engines may cut a line short.
pub fn san_line<S: AsRef<str>>(board: &Board, uci_moves: &[S]) -> Vec<String> {
    let mut board = board.clone();
    let mut line = Vec::with_capacity(uci_moves.len());
    for uci in uci_moves {
        let Ok(mv) = parse_uci(&board, uci.as_ref()) else {
            break;
        };
        line.push(san(&board, mv));
        board.play_unchecked(mv);
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn castling_is_read_in_both_notations_and_written_for_engines() {
        let board = parse_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();
        for (standard, king_to_rook, san_text) in
            [("e1g1", "e1h1", "O-O"), ("e1c1", "e1a1", "O-O-O")]
        {
            let mv = parse_uci(&board, standard).unwrap();
            assert_eq!(mv, parse_uci(&board, king_to_rook).unwrap());
            assert_eq!(uci(&board, mv), standard);
            assert_eq!(san(&board, mv), san_text);
        }
    }

    #[test]
    fn illegal_moves_are_refused_instead_of_crashing() {
        let board = Board::default();
        for text in ["e2e5", "e1g1", "", "e2", "zz99", "e7e5"] {
            assert!(parse_uci(&board, text).is_err(), "{text}");
        }
        assert!(parse_fen("not a position").is_err());
    }

    #[test]
    fn the_same_position_by_another_move_order_has_the_same_key() {
        let a = Line::parse(START_FEN, &["d2d4", "g8f6", "c2c4"]).unwrap().last();
        let b = Line::parse(START_FEN, &["c2c4", "g8f6", "d2d4"]).unwrap().last();
        assert_eq!(book_key(&a), book_key(&b));
        assert_ne!(book_key(&a), book_key(&Board::default()));
    }

    #[test]
    fn a_line_yields_one_position_more_than_it_has_moves() {
        let line = Line::parse(START_FEN, &["f2f3", "e7e5", "g2g4", "d8h4"]).unwrap();
        let positions = line.positions();
        assert_eq!(positions.len(), 5);
        assert_eq!(checkmate_winner(&positions[4]), Some(Color::Black));
        assert_eq!(checkmate_winner(&positions[3]), None);
        assert_eq!(legal_move_count(&positions[0]), 20);
    }

    #[test]
    fn a_line_for_people_stops_at_the_first_move_that_does_not_fit() {
        let board = Board::default();
        assert_eq!(
            san_line(&board, &["e2e4", "e7e5", "g1f3", "a1a8", "b8c6"]),
            ["e4", "e5", "Nf3"]
        );
    }
}
