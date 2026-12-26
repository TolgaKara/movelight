//! Reads chess games in PGN, the text format that every chess site exports.

use std::io::{self, BufRead};

use cozy_chess::{Board, Move};

use crate::Result;
use crate::position::{parse_fen, parse_san};

/// One game as it stands in the file. The moves are not checked yet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Game {
    tags: Vec<(String, String)>,
    movetext: String,
}

/// The moves of a game after checking them.
#[derive(Clone, Debug)]
pub struct Played {
    pub start: Board,
    pub moves: Vec<Move>,
    /// Tenths of a second left after each move, where the file says so.
    pub clocks: Vec<Option<u32>>,
}

impl Game {
    pub fn parse(text: &str) -> Option<Self> {
        Reader::new(text.as_bytes()).next()?.ok()
    }

    pub fn tag(&self, name: &str) -> Option<&str> {
        self.tags.iter().find(|(tag, _)| tag == name).map(|(_, value)| value.as_str())
    }

    /// Whether the game is ordinary chess from the ordinary starting position.
    pub fn is_standard(&self) -> bool {
        self.tag("FEN").is_none()
            && self.tag("Variant").is_none_or(|name| name.eq_ignore_ascii_case("standard"))
    }

    pub fn play(&self) -> Result<Played> {
        let start = match self.tag("FEN") {
            Some(fen) => parse_fen(fen)?,
            None => Board::default(),
        };
        let mut board = start.clone();
        let mut moves = Vec::new();
        let mut clocks = Vec::new();
        for token in Tokens::new(&self.movetext) {
            match token {
                Token::Move(text) => {
                    let mv = if text.starts_with('0') {
                        parse_san(&board, &text.replace('0', "O"))
                    } else {
                        parse_san(&board, text)
                    }?;
                    board.play_unchecked(mv);
                    moves.push(mv);
                    clocks.push(None);
                }
                Token::Comment(text) => {
                    if let (Some(clock), Some(tenths)) = (clocks.last_mut(), clock(text)) {
                        *clock = Some(tenths);
                    }
                }
            }
        }
        Ok(Played { start, moves, clocks })
    }
}

/// Reads one game after another, so that files of any size fit in memory.
pub struct Reader<R> {
    input: R,
    line: Vec<u8>,
    next_tag: Option<(String, String)>,
}

impl<R: BufRead> Reader<R> {
    pub fn new(input: R) -> Self {
        Self { input, line: Vec::new(), next_tag: None }
    }

    fn read_game(&mut self) -> io::Result<Option<Game>> {
        let mut game = Game::default();
        game.tags.extend(self.next_tag.take());
        let mut in_comment = false;
        let mut tags_ended = false;
        loop {
            self.line.clear();
            if self.input.read_until(b'\n', &mut self.line)? == 0 {
                let empty = game.tags.is_empty() && game.movetext.is_empty();
                return Ok((!empty).then_some(game));
            }
            let line = String::from_utf8_lossy(&self.line);
            let line = line.trim();
            if line.is_empty() {
                tags_ended = !game.tags.is_empty();
                continue;
            }
            if !in_comment && let Some(tag) = parse_tag(line) {
                if tags_ended || !game.movetext.is_empty() {
                    self.next_tag = Some(tag);
                    return Ok(Some(game));
                }
                game.tags.push(tag);
                continue;
            }
            for byte in line.bytes() {
                match byte {
                    b'{' => in_comment = true,
                    b'}' => in_comment = false,
                    _ => {}
                }
            }
            game.movetext.push_str(line);
            game.movetext.push('\n');
        }
    }
}

impl<R: BufRead> Iterator for Reader<R> {
    type Item = io::Result<Game>;

    fn next(&mut self) -> Option<Self::Item> {
        self.read_game().transpose()
    }
}

/// Reads a line such as `[White "Morphy, Paul"]`.
fn parse_tag(line: &str) -> Option<(String, String)> {
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    let (name, value) = inner.split_once(char::is_whitespace)?;
    let value = value.trim().strip_prefix('"')?.strip_suffix('"')?;
    if !name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_') {
        return None;
    }
    let mut unescaped = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(char) = chars.next() {
        unescaped.push(if char == '\\' { chars.next().unwrap_or(char) } else { char });
    }
    Some((name.to_owned(), unescaped))
}

#[derive(Debug, PartialEq, Eq)]
enum Token<'a> {
    Move(&'a str),
    Comment(&'a str),
}

/// Splits the move text and drops move numbers, side lines, ratings and the result.
struct Tokens<'a> {
    rest: &'a str,
}

impl<'a> Tokens<'a> {
    fn new(movetext: &'a str) -> Self {
        Self { rest: movetext }
    }

    fn take_until(&mut self, end: impl Fn(char) -> bool) -> &'a str {
        let at = self.rest.find(end).unwrap_or(self.rest.len());
        let (taken, rest) = self.rest.split_at(at);
        self.rest = rest;
        taken
    }

    /// Skips a side line in brackets. Side lines can hold comments and other side lines.
    fn skip_variation(&mut self) {
        let mut depth = 0;
        while let Some(char) = self.rest.chars().next() {
            self.rest = &self.rest[char.len_utf8()..];
            match char {
                '(' => depth += 1,
                ')' => depth -= 1,
                '{' => {
                    self.take_until(|char| char == '}');
                }
                _ => {}
            }
            if depth == 0 {
                return;
            }
        }
    }
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            self.rest = self.rest.trim_start();
            match self.rest.chars().next()? {
                '{' => {
                    self.rest = &self.rest[1..];
                    let comment = self.take_until(|char| char == '}');
                    self.rest = self.rest.strip_prefix('}').unwrap_or_default();
                    return Some(Token::Comment(comment));
                }
                ';' => {
                    self.take_until(|char| char == '\n');
                }
                '(' => self.skip_variation(),
                ')' | '}' => self.rest = &self.rest[1..],
                _ => {
                    let word = self.take_until(|char| {
                        char.is_whitespace() || matches!(char, '{' | '(' | ')' | '}' | ';')
                    });
                    if matches!(word, "1-0" | "0-1" | "1/2-1/2" | "*") {
                        return None;
                    }
                    // Removes a move number that is glued to the move: `12.e4`, `3...c5`.
                    let word = match word
                        .trim_start_matches(|char: char| char.is_ascii_digit())
                    {
                        after if after.starts_with('.') => after.trim_start_matches('.'),
                        _ => word,
                    };
                    let word = word.trim_end_matches(['!', '?']);
                    if word
                        .starts_with(|char: char| char.is_ascii_alphabetic() || char == '0')
                    {
                        return Some(Token::Move(word));
                    }
                }
            }
        }
    }
}

/// Reads the remaining time from a comment such as `[%clk 0:02:57.6]`.
fn clock(comment: &str) -> Option<u32> {
    let (_, after) = comment.split_once("[%clk ")?;
    let (time, _) = after.split_once(']')?;
    let mut seconds = 0.0;
    for part in time.trim().split(':') {
        seconds = seconds * 60.0 + part.parse::<f64>().ok().filter(|part| *part >= 0.0)?;
    }
    // The conversion saturates, so a nonsense clock cannot overflow.
    Some((seconds * 10.0).round() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::position::{START_FEN, san, uci};

    fn sans(played: &Played) -> Vec<String> {
        let mut board = played.start.clone();
        played
            .moves
            .iter()
            .map(|&mv| {
                let text = san(&board, mv);
                board.play_unchecked(mv);
                text
            })
            .collect()
    }

    #[test]
    fn reads_a_lichess_broadcast_game_with_evaluations_and_verdicts() {
        let game = Game::parse(concat!(
            "[Event \"Open\"]\n[White \"Datar, Tejas\"]\n[Variant \"Standard\"]\n\n",
            "1. e4 { [%eval 0.18] [%clk 1:30:56] } 1... c5 { [%eval 0.32] [%clk 1:22:46] } ",
            "2. Nf3?! { [%eval 0.2] } { Inaccuracy. d4 was best. } { [%clk 1:30:44] } 0-1\n",
        ))
        .unwrap();
        assert!(game.is_standard());
        let played = game.play().unwrap();
        assert_eq!(sans(&played), ["e4", "c5", "Nf3"]);
        assert_eq!(played.clocks, [Some(54_560), Some(49_660), Some(54_440)]);
    }

    #[test]
    fn reads_a_chess_com_game_with_tenths_of_a_second() {
        let game = Game::parse(concat!(
            "[Site \"Chess.com\"]\n[CurrentPosition \"8/8/8/8/8/8/8/8 b - -\"]\n\n",
            "1. e4 {[%clk 0:03:00]} 1... e5 {[%clk 0:03:00]} 2. Nc3 {[%clk 0:02:57.6]} 1-0",
        ))
        .unwrap();
        let played = game.play().unwrap();
        assert_eq!(sans(&played), ["e4", "e5", "Nc3"]);
        assert_eq!(played.clocks.last(), Some(&Some(1776)));
    }

    #[test]
    fn skips_side_lines_comments_ratings_and_glued_move_numbers() {
        let game = Game::parse(
            "1.e4 $1 e5 (1...c5 2.Nf3 (2.c3 {a ) bracket}) d6) 2.Nf3! ; the rest\nNc6 3.0-0 *",
        );
        // Castling on move three is illegal, so only the splitting is checked here.
        let game = game.unwrap();
        let moves: Vec<_> = Tokens::new(&game.movetext)
            .filter_map(|token| match token {
                Token::Move(text) => Some(text),
                Token::Comment(_) => None,
            })
            .collect();
        assert_eq!(moves, ["e4", "e5", "Nf3", "Nc6", "0-0"]);
        assert!(game.play().is_err());
    }

    #[test]
    fn castling_with_zeros_is_understood() {
        let game = Game::parse(
            "[FEN \"r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1\"]\n\n1. 0-0 0-0-0 1/2-1/2",
        )
        .unwrap();
        assert!(!game.is_standard());
        assert_eq!(sans(&game.play().unwrap()), ["O-O", "O-O-O"]);
    }

    #[test]
    fn reads_games_one_after_another_even_without_moves() {
        let text = concat!(
            "[Event \"A\"]\n[Result \"*\"]\n\n*\n\n",
            "[Event \"B \\\"quoted\\\"\"]\n\n\n",
            "[Event \"C\"]\n\n1. d4 { a comment\n\n[with a bracket \"line\"]\n} d5 *\n",
        );
        let games: Vec<_> = Reader::new(text.as_bytes()).map(Result::unwrap).collect();
        let events: Vec<_> = games.iter().map(|game| game.tag("Event").unwrap()).collect();
        assert_eq!(events, ["A", "B \"quoted\"", "C"]);
        let last = games[2].play().unwrap();
        assert_eq!(last.start.to_string(), START_FEN);
        assert_eq!(uci(&last.start, last.moves[0]), "d2d4");
        assert_eq!(last.moves.len(), 2);
    }

    #[test]
    fn broken_games_are_reported_without_crashing() {
        for text in
            ["1. e4 e4", "1. Ke2", "1. {", "(", "1. e4 (", "}{)(", "[FEN \"x\"]\n\n1. e4"]
        {
            let game = Game::parse(text).unwrap();
            let _ = game.play();
        }
        assert_eq!(Game::parse(""), None);
    }
}
