//! Runs against the real Stockfish: `cargo test -- --ignored`.

mod common;

use std::sync::Mutex;
use std::time::Duration;

use movelight_core::coach::{Advice, AdviceEvent, AdviceRequest, Coach, LEVELS};
use movelight_core::engine::{Engine, Limit};
use movelight_core::position::{Line, START_FEN, parse_uci, uci};
use movelight_core::review::{Verdict, review};
use movelight_core::score::Score;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio::time::timeout;

/// White mates in two: a queen sacrifice and a rook on the back rank.
const MATE_IN_TWO: &str = "6k1/3qbppp/8/8/8/8/3Q1PPP/3RR1K1 w - - 0 1";
const BEFORE_SCHOLARS_MATE: [&str; 6] = ["e2e4", "e7e5", "d1h5", "b8c6", "f1c4", "g8f6"];

fn line(moves: &[&str]) -> Line {
    Line::parse(START_FEN, moves).unwrap()
}

fn coach() -> (Coach, UnboundedReceiver<Advice>) {
    let (sender, receiver) = unbounded_channel();
    let coach = Coach::new(common::engine(), move |event| match event {
        AdviceEvent::Advice(advice) => _ = sender.send(advice),
        AdviceEvent::Failed { message, .. } => panic!("{message}"),
    });
    (coach, receiver)
}

fn question(id: u32, start_fen: &str, moves: &[&str], choices: u8) -> AdviceRequest {
    AdviceRequest {
        id,
        start_fen: start_fen.into(),
        moves: moves.iter().map(|uci| (*uci).to_owned()).collect(),
        choices,
    }
}

#[tokio::test]
#[ignore = "needs Stockfish"]
async fn counts_the_moves_to_mate_from_whites_point_of_view() {
    let mut engine = Engine::start(&common::engine()).await.unwrap();
    assert!(engine.name.contains("Stockfish"), "{}", engine.name);

    let scholars_mate = line(&BEFORE_SCHOLARS_MATE);
    let answer = engine.search(&scholars_mate, Limit::Millis(300)).await.unwrap();
    assert_eq!(uci(&scholars_mate.last(), answer.best), "h5f7");
    assert_eq!(answer.thoughts.candidates[0].score, Score::Mate(1));

    let fools_mate = line(&["f2f3", "e7e5", "g2g4"]);
    let answer = engine.search(&fools_mate, Limit::Millis(300)).await.unwrap();
    assert_eq!(uci(&fools_mate.last(), answer.best), "d8h4");
    assert_eq!(answer.thoughts.candidates[0].score, Score::Mate(-1));
}

#[tokio::test]
#[ignore = "needs Stockfish"]
async fn an_abandoned_search_does_not_disturb_the_next_one() {
    let mut engine = Engine::start(&common::engine()).await.unwrap();
    let start = line(&[]);
    let unfinished = engine.search(&start, Limit::Millis(60_000));
    assert!(timeout(Duration::from_millis(200), unfinished).await.is_err());

    let position = line(&BEFORE_SCHOLARS_MATE);
    let answer = engine.search(&position, Limit::Millis(300)).await.unwrap();
    assert_eq!(uci(&position.last(), answer.best), "h5f7");
}

#[tokio::test]
#[ignore = "needs Stockfish"]
async fn a_finished_game_is_refused() {
    let mut engine = Engine::start(&common::engine()).await.unwrap();
    let mated = line(&["f2f3", "e7e5", "g2g4", "d8h4"]);
    assert!(engine.search(&mated, Limit::Millis(100)).await.is_err());
}

#[tokio::test]
#[ignore = "needs Stockfish"]
async fn advice_comes_at_once_and_follows_the_latest_question() {
    let (coach, mut advice) = coach();
    coach.ask(question(1, START_FEN, &[], 3));
    let first = timeout(Duration::from_secs(10), advice.recv()).await.unwrap().unwrap();
    assert_eq!((first.id, first.choices.len()), (1, 3));
    assert!(!first.choices[0].san.is_empty());

    coach.ask(question(2, START_FEN, &BEFORE_SCHOLARS_MATE, 1));
    let answer = timeout(Duration::from_secs(1), async {
        loop {
            let advice = advice.recv().await.unwrap();
            if advice.id == 2 {
                return advice;
            }
        }
    });
    let answer = answer.await.expect("the first question must not block the second");
    assert_eq!(answer.choices[0].san[0], "Qxf7#");
    assert_eq!(answer.choices[0].score, Score::Mate(1));
}

#[tokio::test]
#[ignore = "needs Stockfish"]
async fn advice_can_be_stopped() {
    let (coach, mut advice) = coach();
    coach.ask(question(1, START_FEN, &[], 1));
    advice.recv().await.unwrap();
    coach.stop();
    let last = timeout(Duration::from_secs(2), async {
        loop {
            let advice = advice.recv().await.unwrap();
            if advice.finished {
                return;
            }
        }
    });
    last.await.expect("stopping ends the search");
    let silence = timeout(Duration::from_millis(400), advice.recv()).await;
    assert!(silence.is_err(), "nothing comes after stopping");
}

#[tokio::test]
#[ignore = "needs Stockfish"]
async fn there_are_never_more_choices_than_legal_moves() {
    let (coach, mut advice) = coach();
    // Black is in check and has a single move.
    coach.ask(question(1, "7k/8/8/8/8/8/6q1/K6R b - - 0 1", &[], 5));
    let advice = timeout(Duration::from_secs(10), advice.recv()).await.unwrap().unwrap();
    assert!((1..=5).contains(&advice.choices.len()));
}

#[tokio::test]
#[ignore = "needs Stockfish"]
async fn opponents_of_every_level_make_legal_moves() {
    let (coach, _advice) = coach();
    let position = line(&["e2e4", "c7c5", "g1f3"]);
    for level in LEVELS {
        let reply = coach.reply(&position, level.id).await.unwrap();
        assert!(position.last().is_legal(reply), "{}", level.name);
    }
    coach.new_game().await.unwrap();
    assert!(coach.reply(&position, 99).await.is_err());
}

#[tokio::test]
#[ignore = "needs Stockfish"]
async fn a_hanging_queen_is_a_blunder_and_the_best_move_is_named() {
    let (coach, _advice) = coach();
    let position = line(&["e2e4", "e7e5", "d1h5", "b8c6"]);
    let board = position.last();
    let judge = async |text| {
        let mv = parse_uci(&board, text).unwrap();
        coach.judge(&position, mv).await.unwrap()
    };
    // The pawn on f7 is protected by the king.
    let blunder = judge("h5f7").await;
    assert_eq!(blunder.verdict, Verdict::Blunder);
    assert!(blunder.chances_after < 15.0, "{blunder:?}");
    assert!(!blunder.best_line.is_empty());
    let best = judge(&blunder.best).await;
    assert_eq!(best.verdict, Verdict::Best);
}

#[tokio::test]
#[ignore = "needs Stockfish"]
async fn a_move_that_gives_mate_is_the_best_move() {
    let (coach, _advice) = coach();
    let position = line(&BEFORE_SCHOLARS_MATE);
    let mate = parse_uci(&position.last(), "h5f7").unwrap();
    assert_eq!(coach.judge(&position, mate).await.unwrap().verdict, Verdict::Best);
}

#[tokio::test]
#[ignore = "needs Stockfish"]
async fn a_review_finds_the_move_that_lost_the_game() {
    let mut moves = BEFORE_SCHOLARS_MATE.to_vec();
    moves.push("h5f7");
    let steps = Mutex::new(Vec::new());
    let review = review(
        &common::engine(),
        &line(&moves),
        |_, _| false,
        |done, total| {
            steps.lock().unwrap().push((done, total));
        },
    )
    .await
    .unwrap();
    assert_eq!(review.moves[5].san, "Nf6");
    assert_eq!(review.moves[5].verdict, Verdict::Blunder);
    assert_eq!(review.moves[6].verdict, Verdict::Best);
    assert_eq!(review.moves[6].white_chances, 100.0);
    assert_eq!((review.white.blunders, review.black.blunders), (0, 1));
    assert!(review.black.accuracy < review.white.accuracy);
    assert_eq!(*steps.lock().unwrap(), (1..=8).map(|done| (done, 8)).collect::<Vec<_>>());
}

#[tokio::test]
#[ignore = "needs Stockfish"]
async fn the_countdown_to_mate_falls_with_every_good_move() {
    let mut engine = Engine::start(&common::engine()).await.unwrap();
    let mut position = Line::parse(MATE_IN_TWO, &[] as &[&str]).unwrap();
    let mut left = None;
    while movelight_core::position::checkmate_winner(&position.last()).is_none() {
        let answer = engine.search(&position, Limit::Millis(500)).await.unwrap();
        let Score::Mate(moves) = answer.thoughts.candidates[0].score else {
            panic!("the mate is forced: {:?}", answer.thoughts);
        };
        assert!(left.is_none_or(|left| moves <= left), "{left:?} {moves}");
        left = Some(moves);
        position.moves.push(answer.best);
    }
    assert_eq!(left, Some(1));
}
