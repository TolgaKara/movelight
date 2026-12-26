//! Runs against the real training data: `cargo test -- --ignored`.

mod common;

use std::time::Instant;

use movelight_core::book::{Book, Outcome};
use movelight_core::position::{Line, START_FEN, checkmate_winner};
use movelight_core::puzzles::{EVERYTHING, Puzzles};

fn puzzles() -> Puzzles {
    Puzzles::open(&common::data("puzzles.db")).expect("run `pnpm setup:data` first")
}

fn book() -> Book {
    Book::open(&common::data("book.db")).expect("run `pnpm setup:data` first")
}

#[test]
#[ignore = "needs the training data"]
fn every_theme_has_sound_puzzles_at_every_strength() {
    let puzzles = puzzles();
    let themes = puzzles.themes().unwrap();
    assert_eq!(themes[0].key, EVERYTHING);
    assert!(themes[0].count > 4_000_000);
    for theme in &themes {
        for rating in [600, 1200, 1800, 2400] {
            let puzzle = puzzles.pick(&theme.key, rating, |_| Ok(false)).unwrap();
            if theme.key != EVERYTHING {
                assert!(puzzle.themes.contains(&theme.key), "{theme:?} {puzzle:?}");
            }
            // The opponent moves first and the player moves last.
            assert_eq!(puzzle.moves.len() % 2, 0, "{puzzle:?}");
            let end = Line::parse(&puzzle.start_fen, &puzzle.moves).unwrap().last();
            if puzzle.themes.iter().any(|key| key.starts_with("mateIn")) {
                assert!(checkmate_winner(&end).is_some(), "{puzzle:?}");
            }
            assert_eq!(puzzles.get(&puzzle.name).unwrap().moves, puzzle.moves);
        }
    }
}

#[test]
#[ignore = "needs the training data"]
fn common_themes_offer_puzzles_close_to_the_wanted_rating() {
    let puzzles = puzzles();
    for theme in [EVERYTHING, "fork", "pin", "mateIn1", "mateIn2", "backRankMate"] {
        for rating in [800, 1300, 1800] {
            let puzzle = puzzles.pick(theme, rating, |_| Ok(false)).unwrap();
            assert!(puzzle.rating.abs_diff(rating) <= 150, "{theme} {rating} {puzzle:?}");
        }
    }
}

#[test]
#[ignore = "needs the training data"]
fn the_book_knows_the_usual_openings() {
    let book = book();
    let page = book.page(&Line::parse(START_FEN, &[] as &[&str]).unwrap()).unwrap();
    assert!(page.games > 200_000);
    let first: Vec<_> = page.replies.iter().take(2).map(|reply| &reply.san).collect();
    assert_eq!(first, ["e4", "d4"]);
    assert_eq!(page.models.len(), 4);
    assert!(page.models.iter().all(|game| game.outcome != Outcome::Draw));

    let sicilian = Line::parse(START_FEN, &["e2e4", "c7c5", "g1f3"]).unwrap();
    let page = book.page(&sicilian).unwrap();
    assert!(page.opening.unwrap().name.starts_with("Sicilian Defense"));
    assert_eq!(page.replies[0].san, "d6");
    assert!(book.is_theory(&sicilian.last(), "b8c6").unwrap());

    let found = book.search("najdorf", 5).unwrap();
    let first = &found[0].opening;
    assert!(first.name.contains("Najdorf") && first.games > 1_000, "{found:?}");
    let najdorf = book.opening(first.id).unwrap();
    assert_eq!(najdorf.san[..4], ["e4", "c5", "Nf3", "d6"]);
}

#[test]
#[ignore = "needs the training data"]
fn model_games_pass_through_the_position_they_illustrate() {
    let book = book();
    for moves in
        [vec!["e2e4", "e7e5", "g1f3", "b8c6", "f1b5"], vec!["d2d4", "d7d5", "c2c4"]]
    {
        let line = Line::parse(START_FEN, &moves).unwrap();
        for model in book.page(&line).unwrap().models {
            let game = book.game(model.id).unwrap();
            let positions = Line::parse(START_FEN, &game.moves).unwrap().positions();
            assert!(positions.iter().any(|board| board.same_position(&line.last())));
        }
    }
}

#[test]
#[ignore = "needs the training data"]
fn lookups_are_quick_enough_to_go_unnoticed() {
    let (puzzles, book) = (puzzles(), book());
    let line = Line::parse(START_FEN, &["e2e4", "e7e5", "g1f3"]).unwrap();
    // The first lookup of each kind reads from the disk.
    puzzles.pick(EVERYTHING, 1500, |_| Ok(false)).unwrap();
    book.page(&line).unwrap();

    let started = Instant::now();
    for _ in 0..100 {
        puzzles.pick(EVERYTHING, 1500, |_| Ok(false)).unwrap();
        book.page(&line).unwrap();
    }
    let average = started.elapsed() / 100;
    println!("one puzzle and one book page: {average:?}");
    assert!(average.as_millis() < 50, "{average:?}");
}
