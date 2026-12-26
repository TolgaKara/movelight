//! Endings that every player must be able to win, with a new position each time.

use cozy_chess::{BitBoard, Board, BoardBuilder, Color, Piece, Square, get_king_moves};
use rand::Rng;
use rand::seq::IndexedRandom;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The pieces that White has besides the king. Black has only the king.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Ending {
    TwoRooks,
    Queen,
    Rook,
    TwoBishops,
    BishopAndKnight,
}

impl Ending {
    /// From the easiest to the hardest.
    pub const ALL: [Self; 5] =
        [Self::TwoRooks, Self::Queen, Self::Rook, Self::TwoBishops, Self::BishopAndKnight];

    fn pieces(self) -> &'static [Piece] {
        match self {
            Self::TwoRooks => &[Piece::Rook, Piece::Rook],
            Self::Queen => &[Piece::Queen],
            Self::Rook => &[Piece::Rook],
            Self::TwoBishops => &[Piece::Bishop, Piece::Bishop],
            Self::BishopAndKnight => &[Piece::Bishop, Piece::Knight],
        }
    }

    /// A random position with White to move, in which White can always force mate.
    pub fn start(self, random: &mut impl Rng) -> Board {
        loop {
            if let Some(board) = self.attempt(random) {
                return board;
            }
        }
    }

    fn attempt(self, random: &mut impl Rng) -> Option<Board> {
        let mut builder = BoardBuilder::empty();
        // From the centre the king has to be driven to the edge first.
        let black_king = *CENTRE.choose(random)?;
        *builder.square_mut(black_king) = Some((Piece::King, Color::Black));
        let mut taken = black_king.bitboard();
        let mut bishops = BitBoard::EMPTY;
        for &piece in [Piece::King].iter().chain(self.pieces()) {
            // Black must not be able to take a piece.
            let free = !(taken | get_king_moves(black_king));
            let square = free.into_iter().collect::<Vec<_>>().choose(random).copied()?;
            *builder.square_mut(square) = Some((piece, Color::White));
            taken |= square.bitboard();
            if piece == Piece::Bishop {
                bishops |= square.bitboard();
            }
        }
        // Two bishops on squares of the same colour cannot give mate.
        if self == Self::TwoBishops && (bishops & BitBoard::DARK_SQUARES).len() != 1 {
            return None;
        }
        // Building fails when Black is in check although it is White's turn.
        builder.build().ok()
    }
}

const CENTRE: [Square; 4] = [Square::D4, Square::E4, Square::D5, Square::E5];

#[cfg(test)]
mod tests {
    use super::*;
    use cozy_chess::GameStatus;

    #[test]
    fn every_ending_starts_from_a_sound_position() {
        for ending in Ending::ALL {
            for _ in 0..300 {
                let board = ending.start(&mut rand::rng());
                assert_eq!(board.side_to_move(), Color::White);
                assert_eq!(board.status(), GameStatus::Ongoing);
                assert_eq!(board.occupied().len() as usize, ending.pieces().len() + 2);
                let black_king = board.king(Color::Black);
                assert!(
                    (get_king_moves(black_king) & board.colors(Color::White)).is_empty()
                );
            }
        }
    }

    #[test]
    fn two_bishops_stand_on_different_colours() {
        for _ in 0..300 {
            let board = Ending::TwoBishops.start(&mut rand::rng());
            let bishops = board.pieces(Piece::Bishop);
            assert_eq!((bishops & BitBoard::DARK_SQUARES).len(), 1);
        }
    }

    #[test]
    fn starting_positions_vary() {
        let positions: std::collections::HashSet<_> =
            (0..50).map(|_| Ending::Queen.start(&mut rand::rng()).to_string()).collect();
        assert!(positions.len() > 40);
    }
}
