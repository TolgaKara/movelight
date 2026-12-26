//! The text protocol that chess engines speak.

use crate::score::Score;

#[derive(Debug, PartialEq, Eq)]
pub enum Message {
    Name(String),
    UciOk,
    ReadyOk,
    Info(Info),
    BestMove(Option<String>),
    /// Anything Movelight has no use for.
    Other,
}

/// What the engine thinks so far about one of the best moves.
#[derive(Debug, PartialEq, Eq)]
pub struct Info {
    /// 1 is the best move, 2 the second best, and so on.
    pub rank: usize,
    pub depth: u32,
    pub nodes_per_second: u32,
    /// From the point of view of the side to move.
    pub score: Score,
    pub moves: Vec<String>,
}

pub fn parse(line: &str) -> Message {
    let mut words = line.split_ascii_whitespace();
    match words.next() {
        Some("id") if words.next() == Some("name") => {
            Message::Name(words.collect::<Vec<_>>().join(" "))
        }
        Some("uciok") => Message::UciOk,
        Some("readyok") => Message::ReadyOk,
        Some("bestmove") => Message::BestMove(
            words.next().filter(|word| *word != "(none)").map(str::to_owned),
        ),
        Some("info") => parse_info(words).map_or(Message::Other, Message::Info),
        _ => Message::Other,
    }
}

/// Returns nothing for reports without an exact score, such as `info string` lines and
/// the upper and lower bounds that the engine prints while it is still unsure.
fn parse_info<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<Info> {
    let mut rank = 1;
    let mut depth = 0;
    let mut nodes_per_second = 0;
    let mut score = None;
    while let Some(word) = words.next() {
        match word {
            "string" | "upperbound" | "lowerbound" => return None,
            "multipv" => rank = words.next()?.parse().ok()?,
            "depth" => depth = words.next()?.parse().ok()?,
            "nps" => {
                let speed: u64 = words.next()?.parse().ok()?;
                nodes_per_second = u32::try_from(speed).unwrap_or(u32::MAX);
            }
            "score" => {
                score = Some(match (words.next()?, words.next()?.parse().ok()?) {
                    ("cp", value) => Score::Cp(value),
                    ("mate", moves) => Score::Mate(moves),
                    _ => return None,
                });
            }
            "pv" => {
                return Some(Info {
                    rank,
                    depth,
                    nodes_per_second,
                    score: score?,
                    moves: words.map(str::to_owned).collect(),
                });
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_scores_in_pawns_and_in_moves_to_mate() {
        assert_eq!(
            parse(concat!(
                "info depth 23 seldepth 45 multipv 2 score cp -18 nodes 4434288 nps 2846141 ",
                "hashfull 85 tbhits 0 time 1558 pv e2e4 e7e5 g1f3"
            )),
            Message::Info(Info {
                rank: 2,
                depth: 23,
                nodes_per_second: 2_846_141,
                score: Score::Cp(-18),
                moves: ["e2e4", "e7e5", "g1f3"].map(String::from).to_vec(),
            })
        );
        let Message::Info(info) =
            parse("info depth 7 score mate -2 wdl 0 0 1000 pv g7g8 h6g5")
        else {
            panic!("this line has a score");
        };
        assert_eq!((info.rank, info.score), (1, Score::Mate(-2)));
    }

    #[test]
    fn ignores_reports_that_are_not_a_final_opinion() {
        for line in [
            "info depth 26 multipv 1 score cp 32 upperbound nodes 13 nps 9 time 1 pv e2e4 c7c5",
            "info depth 26 multipv 1 score cp 32 lowerbound nodes 13 nps 9 time 1 pv e2e4",
            "info string NNUE evaluation using nn-1a298aa575a0.nnue pv",
            "info depth 0 score mate 0",
            "info depth 12 currmove e2e4 currmovenumber 1",
            "info depth",
            "Stockfish 19 by the Stockfish developers (see AUTHORS file)",
            "",
        ] {
            assert_eq!(parse(line), Message::Other, "{line}");
        }
    }

    #[test]
    fn reads_the_chosen_move() {
        assert_eq!(
            parse("bestmove e2e4 ponder e7e5"),
            Message::BestMove(Some("e2e4".into()))
        );
        assert_eq!(parse("bestmove (none)"), Message::BestMove(None));
        assert_eq!(parse("id name Stockfish 19"), Message::Name("Stockfish 19".into()));
        assert_eq!(parse("id author the Stockfish developers"), Message::Other);
    }
}
