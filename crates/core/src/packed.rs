//! Compact storage for millions of positions, moves and puzzle names.

use cozy_chess::{Board, BoardBuilder, Color, File, Move, Piece, Rank, Square};

use crate::{Error, Result};

const NO_EN_PASSANT: u8 = 8;

/// Packs a position into 10 bytes plus half a byte for each piece. The move counters
/// are left out.
pub fn pack_board(board: &Board) -> Vec<u8> {
    let occupied = board.occupied();
    let mut bytes = Vec::with_capacity(26);
    bytes.extend_from_slice(&occupied.0.to_le_bytes());

    let mut half: Option<u8> = None;
    for square in occupied {
        let piece = board.piece_on(square).expect("the square is occupied") as u8;
        let color = u8::from(board.color_on(square) == Some(Color::Black));
        let nibble = piece | color << 3;
        match half.take() {
            None => half = Some(nibble),
            Some(low) => bytes.push(low | nibble << 4),
        }
    }
    bytes.extend(half);

    let white = board.castle_rights(Color::White);
    let black = board.castle_rights(Color::Black);
    bytes.push(
        u8::from(board.side_to_move() == Color::Black)
            | u8::from(white.short.is_some()) << 1
            | u8::from(white.long.is_some()) << 2
            | u8::from(black.short.is_some()) << 3
            | u8::from(black.long.is_some()) << 4,
    );
    bytes.push(board.en_passant().map_or(NO_EN_PASSANT, |file| file as u8));
    bytes
}

pub fn unpack_board(bytes: &[u8]) -> Result<Board> {
    let damaged = || Error::Data("a stored position is damaged".into());

    let (occupied, rest) = bytes.split_first_chunk::<8>().ok_or_else(damaged)?;
    let occupied = cozy_chess::BitBoard(u64::from_le_bytes(*occupied));
    let (pieces, state) =
        rest.split_at_checked((occupied.len() as usize).div_ceil(2)).ok_or_else(damaged)?;
    let &[flags, en_passant] = state else {
        return Err(damaged());
    };

    let mut builder = BoardBuilder::empty();
    for (index, square) in occupied.into_iter().enumerate() {
        let nibble = pieces[index / 2] >> (index % 2 * 4) & 0xf;
        let piece = Piece::try_index(usize::from(nibble & 7)).ok_or_else(damaged)?;
        let color = if nibble & 8 == 0 { Color::White } else { Color::Black };
        *builder.square_mut(square) = Some((piece, color));
    }
    if flags & 1 != 0 {
        builder.side_to_move = Color::Black;
    }
    // Only standard chess is stored, so the rooks castle from the a and h files.
    for (color, short, long) in [(Color::White, 1, 2), (Color::Black, 3, 4)] {
        let rights = builder.castle_rights_mut(color);
        rights.short = (flags >> short & 1 != 0).then_some(File::H);
        rights.long = (flags >> long & 1 != 0).then_some(File::A);
    }
    if en_passant != NO_EN_PASSANT {
        let file = File::try_index(usize::from(en_passant)).ok_or_else(damaged)?;
        let rank = Rank::Third.relative_to(!builder.side_to_move);
        builder.en_passant = Some(Square::new(file, rank));
    }
    builder.build().map_err(|_| damaged())
}

/// Packs moves into two bytes each.
pub fn pack_moves(moves: &[Move]) -> Vec<u8> {
    moves.iter().flat_map(|mv| pack_move(*mv).to_le_bytes()).collect()
}

pub fn pack_move(mv: Move) -> u16 {
    let promotion = mv.promotion.map_or(0, |piece| piece as u16 + 1);
    mv.from as u16 | (mv.to as u16) << 6 | promotion << 12
}

pub fn unpack_move(bits: u16) -> Result<Move> {
    let promotion = match bits >> 12 {
        0 => None,
        piece => Some(
            Piece::try_index(usize::from(piece - 1))
                .ok_or_else(|| Error::Data("a stored move is damaged".into()))?,
        ),
    };
    Ok(Move {
        from: Square::index(usize::from(bits & 0x3f)),
        to: Square::index(usize::from(bits >> 6 & 0x3f)),
        promotion,
    })
}

/// Unpacks a game or a solution and checks that every move is legal from `start`.
pub fn unpack_moves(start: &Board, bytes: &[u8]) -> Result<Vec<Move>> {
    let mut board = start.clone();
    bytes
        .chunks(2)
        .map(|pair| {
            let bits = <[u8; 2]>::try_from(pair)
                .map_err(|_| Error::Data("a stored game is damaged".into()))?;
            let mv = unpack_move(u16::from_le_bytes(bits))?;
            board
                .try_play(mv)
                .map_err(|_| Error::Data("a stored game is damaged".into()))?;
            Ok(mv)
        })
        .collect()
}

const PUZZLE_NAME_LENGTH: usize = 5;

/// Lichess names each puzzle with five letters or digits. The number keeps that name.
pub fn puzzle_number(name: &str) -> Option<u32> {
    if name.len() != PUZZLE_NAME_LENGTH {
        return None;
    }
    name.bytes().try_fold(0, |number: u32, byte| {
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'A'..=b'Z' => byte - b'A' + 10,
            b'a'..=b'z' => byte - b'a' + 36,
            _ => return None,
        };
        Some(number * 62 + u32::from(digit))
    })
}

pub fn puzzle_name(mut number: u32) -> String {
    let mut name = [b'0'; PUZZLE_NAME_LENGTH];
    for slot in name.iter_mut().rev() {
        let digit = (number % 62) as u8;
        *slot = match digit {
            0..=9 => b'0' + digit,
            10..=35 => b'A' + digit - 10,
            _ => b'a' + digit - 36,
        };
        number /= 62;
    }
    name.iter().map(|&byte| char::from(byte)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::position::{Line, START_FEN, parse_fen};

    #[test]
    fn positions_survive_packing() {
        for fen in [
            START_FEN,
            "r3k2r/8/8/8/8/8/8/R3K2R b Kq - 0 1",
            "rnbqkb1r/ppp1pppp/5n2/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 1",
            "rnbqkbnr/pppp1ppp/8/8/3Pp3/8/PPP2PPP/RNBQKBNR b KQkq d3 0 1",
            "8/8/8/8/8/1k6/8/K6q w - - 0 1",
            "q3k1nr/1pp1nQpp/3p4/1P2p3/4P3/B1PP1b2/B5PP/5K2 b k - 0 1",
        ] {
            let board = parse_fen(fen).unwrap();
            let bytes = pack_board(&board);
            assert!(bytes.len() <= 26, "{} bytes", bytes.len());
            assert_eq!(unpack_board(&bytes).unwrap().to_string(), fen);
        }
    }

    #[test]
    fn damaged_positions_are_reported() {
        let bytes = pack_board(&Board::default());
        assert!(unpack_board(&[]).is_err());
        assert!(unpack_board(&bytes[..bytes.len() - 1]).is_err());
        let mut no_king = bytes.clone();
        no_king[8..24].fill(0);
        assert!(unpack_board(&no_king).is_err());
    }

    #[test]
    fn moves_survive_packing_with_castling_and_promotion() {
        let start = "r3k3/P6P/8/8/8/8/8/R3K2R w KQq - 0 1";
        let line = Line::parse(start, &["e1g1", "e8c8", "a7a8q", "c8d7", "h7h8n"]).unwrap();
        let bytes = pack_moves(&line.moves);
        assert_eq!(bytes.len(), 10);
        assert_eq!(unpack_moves(&line.start, &bytes).unwrap(), line.moves);
        assert!(unpack_moves(&Board::default(), &bytes).is_err());
    }

    #[test]
    fn puzzle_names_survive_as_numbers() {
        for name in ["00sHx", "zzzzz", "00000", "A1b2C"] {
            assert_eq!(puzzle_name(puzzle_number(name).unwrap()), name);
        }
        for name in ["", "abcd", "abcdef", "ab-de", "äbcd"] {
            assert_eq!(puzzle_number(name), None, "{name}");
        }
    }
}
