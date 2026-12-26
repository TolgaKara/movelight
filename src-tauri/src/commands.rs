//! What the interface can ask for. Each command is a thin layer over `movelight-core`.

use movelight_core::book::{BookPage, MasterGameMoves, OpeningLine};
use movelight_core::bot::{BotRules, OnlineBot};
use movelight_core::coach::{AdviceRequest, Judgement, LEVELS, Level};
use movelight_core::cozy_chess::Board;
use movelight_core::import::{Order, Site, import};
use movelight_core::mates::Ending;
use movelight_core::packed::puzzle_number;
use movelight_core::position::{self, Line, START_FEN};
use movelight_core::puzzles::{EVERYTHING, Puzzle, Theme, ThemeResult};
use movelight_core::review::{Review, review};
use movelight_core::store::{
    Answered, DueCard, GameFilter, GameRecord, GameSummary, MistakeCard, OpeningResult,
    Progress, Settings, now,
};
use movelight_core::training::CardKind;
use movelight_core::{Error, Result};
use serde::Serialize;
use tauri::{AppHandle, Runtime, State};
use ts_rs::TS;

use crate::state::{App, send};

/// How many of the last answers count for the strengths and weaknesses.
const RECENT_ANSWERS: u32 = 600;
const SEARCH_RESULTS: u32 = 60;

#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Overview {
    pub version: &'static str,
    pub settings: Settings,
    pub levels: Vec<Level>,
    pub data: Option<DataSize>,
    /// Why there is no training data.
    pub problem: Option<String>,
}

#[derive(Clone, Copy, Serialize, TS)]
#[ts(export)]
pub struct DataSize {
    pub puzzles: u32,
    pub openings: u32,
    pub games: u32,
}

#[derive(Clone, Copy, Serialize, TS)]
#[ts(export)]
pub struct ReviewProgress {
    pub game: u32,
    pub done: usize,
    pub total: usize,
}

#[derive(Clone, Copy, Serialize, TS)]
#[ts(export)]
pub struct ImportProgress {
    pub received: u32,
    pub added: u32,
}

#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct BotStatus {
    /// The name of the connected bot account.
    pub name: Option<String>,
    pub playing: bool,
}

// General

#[tauri::command(async)]
pub fn overview(app: State<'_, App>) -> Result<Overview> {
    let size = |app: &App| -> Result<DataSize> {
        let training = app.training()?;
        let book = training.book.size()?;
        let themes = training.puzzles.themes()?;
        let puzzles = themes.iter().find(|theme| theme.key == EVERYTHING);
        Ok(DataSize {
            puzzles: puzzles.map_or(0, |theme| theme.count),
            openings: book.openings,
            games: book.games,
        })
    };
    let (data, problem) = match size(&app) {
        Ok(size) => (Some(size), None),
        Err(error) => (None, Some(error.to_string())),
    };
    Ok(Overview {
        version: env!("CARGO_PKG_VERSION"),
        settings: app.store.settings()?,
        levels: LEVELS.to_vec(),
        data,
        problem,
    })
}

#[tauri::command(async)]
pub fn save_settings(app: State<'_, App>, settings: Settings) -> Result<()> {
    app.store.save_settings(&settings)
}

// Coach

#[tauri::command]
pub fn ask_coach(app: State<'_, App>, question: AdviceRequest) {
    app.coach.ask(question);
}

#[tauri::command]
pub fn stop_coach(app: State<'_, App>) {
    app.coach.stop();
}

#[tauri::command]
pub async fn new_game(app: State<'_, App>) -> Result<()> {
    app.coach.new_game().await
}

#[tauri::command]
pub async fn opponent_move(
    app: State<'_, App>,
    start_fen: String,
    moves: Vec<String>,
    level: u8,
) -> Result<String> {
    let line = Line::parse(&start_fen, &moves)?;
    let reply = app.coach.reply(&line, level).await?;
    Ok(position::uci(&line.last(), reply))
}

/// Judges `played`, which follows after `moves`.
#[tauri::command]
pub async fn judge_move(
    app: State<'_, App>,
    start_fen: String,
    moves: Vec<String>,
    played: String,
) -> Result<Judgement> {
    let line = Line::parse(&start_fen, &moves)?;
    let board = line.last();
    let mv = position::parse_uci(&board, &played)?;
    let mut judgement = app.coach.judge(&line, mv).await?;
    let is_theory = start_fen == START_FEN && is_theory(&app, &board, &played);
    judgement.verdict = judgement.verdict.with_theory(is_theory);
    Ok(judgement)
}

/// Without the book, no move counts as theory.
fn is_theory(app: &App, board: &Board, uci: &str) -> bool {
    app.training()
        .and_then(|training| training.book.is_theory(board, uci))
        .unwrap_or_default()
}

// Openings

#[tauri::command(async)]
pub fn book_page(app: State<'_, App>, moves: Vec<String>) -> Result<BookPage> {
    app.training()?.book.page(&Line::parse(START_FEN, &moves)?)
}

#[tauri::command(async)]
pub fn find_openings(app: State<'_, App>, text: String) -> Result<Vec<OpeningLine>> {
    app.training()?.book.search(&text, SEARCH_RESULTS)
}

#[tauri::command(async)]
pub fn opening_line(app: State<'_, App>, id: u32) -> Result<OpeningLine> {
    app.training()?.book.opening(id)
}

#[tauri::command(async)]
pub fn master_game(app: State<'_, App>, id: u32) -> Result<MasterGameMoves> {
    app.training()?.book.game(id)
}

// Puzzles and repetition

#[tauri::command(async)]
pub fn themes(app: State<'_, App>) -> Result<Vec<Theme>> {
    app.training()?.puzzles.themes()
}

/// A new puzzle whose rating differs from the player's by about `offset`.
#[tauri::command(async)]
pub fn next_puzzle(app: State<'_, App>, theme: String, offset: i16) -> Result<Puzzle> {
    let rating = app.store.rating()?.saturating_add_signed(offset).clamp(400, 3200);
    app.training()?.puzzles.pick(&theme, rating, |number| app.store.has_seen(number))
}

#[tauri::command(async)]
pub fn puzzle(app: State<'_, App>, name: String) -> Result<Puzzle> {
    app.training()?.puzzles.get(&name)
}

/// Returns the new rating, or nothing if the puzzle was only repeated.
#[tauri::command(async)]
pub fn answer_puzzle(
    app: State<'_, App>,
    name: String,
    solved: bool,
    millis: u32,
) -> Result<Option<Answered>> {
    let puzzle = app.training()?.puzzles.get(&name)?;
    let number = puzzle_number(&name).ok_or_else(|| Error::NotFound(name.clone()))?;
    let answered = if app.store.has_seen(number)? {
        None
    } else {
        Some(app.store.answer_puzzle(number, puzzle.rating, solved, millis, now())?)
    };
    app.store.answer_card(CardKind::Puzzle, &name, solved, !solved, now())?;
    Ok(answered)
}

#[tauri::command(async)]
pub fn next_due(app: State<'_, App>, kind: CardKind) -> Result<Option<DueCard>> {
    app.store.next_due(kind, now())
}

#[tauri::command(async)]
pub fn answer_card(
    app: State<'_, App>,
    kind: CardKind,
    subject: String,
    correct: bool,
) -> Result<()> {
    app.store.answer_card(kind, &subject, correct, true, now())
}

#[tauri::command(async)]
pub fn start_ending(ending: Ending) -> String {
    ending.start(&mut rand::rng()).to_string()
}

#[tauri::command(async)]
pub fn finish_ending(
    app: State<'_, App>,
    ending: Ending,
    won: bool,
    moves: u32,
) -> Result<()> {
    app.store.finish_ending(ending, won, moves, now())
}

#[tauri::command(async)]
pub fn progress(app: State<'_, App>) -> Result<Progress> {
    app.store.progress(now())
}

#[tauri::command(async)]
pub fn theme_results(app: State<'_, App>) -> Result<Vec<ThemeResult>> {
    let answers = app.store.recent_answers(RECENT_ANSWERS)?;
    app.training()?.puzzles.theme_results(&answers)
}

// The player's own games

/// Fetches the newest games. Returns how many of them are new.
#[tauri::command]
pub async fn import_games<R: Runtime>(
    handle: AppHandle<R>,
    app: State<'_, App>,
    site: Site,
    player: String,
    limit: usize,
) -> Result<u32> {
    let (here, newest) = app.store.imported(site, &player)?;
    // With enough games here already, only the ones since then are missing.
    let after = newest.filter(|_| here >= limit);
    let mut progress = ImportProgress { received: 0, added: 0 };
    let order = Order { site, player, limit, after };
    import(&app.client, &app.addresses, &order, |game| {
        let line = Line { start: Board::default(), moves: game.moves.clone() };
        let opening = match app.training() {
            Ok(training) => training.book.opening_of(&line)?,
            Err(_) => None,
        };
        let name = opening.map(|opening| opening.name).unwrap_or_default();
        progress.received += 1;
        progress.added += u32::from(app.store.add_game(&game, &name)?);
        send(&handle, "import", &progress);
        Ok(())
    })
    .await?;
    Ok(progress.added)
}

#[tauri::command(async)]
pub fn games(app: State<'_, App>, filter: GameFilter) -> Result<Vec<GameSummary>> {
    app.store.games(filter)
}

#[tauri::command(async)]
pub fn game(app: State<'_, App>, id: u32) -> Result<GameRecord> {
    app.store.game(id)
}

#[tauri::command(async)]
pub fn unreviewed_games(app: State<'_, App>, limit: u32) -> Result<Vec<u32>> {
    app.store.unreviewed(limit)
}

#[tauri::command]
pub async fn review_game<R: Runtime>(
    handle: AppHandle<R>,
    app: State<'_, App>,
    id: u32,
) -> Result<Review> {
    let _turn = app.reviewing.lock().await;
    let line = Line::parse(START_FEN, &app.store.game(id)?.moves)?;
    let result = review(
        &app.engine,
        &line,
        |board, uci| is_theory(&app, board, uci),
        |done, total| send(&handle, "review", &ReviewProgress { game: id, done, total }),
    )
    .await?;
    app.store.save_review(id, &result, now())?;
    Ok(result)
}

#[tauri::command(async)]
pub fn mistake(app: State<'_, App>, id: u32) -> Result<MistakeCard> {
    app.store.mistake(id)
}

#[tauri::command(async)]
pub fn opening_results(app: State<'_, App>) -> Result<Vec<OpeningResult>> {
    app.store.opening_results()
}

// Lichess bot

#[tauri::command]
pub async fn bot_status(app: State<'_, App>) -> Result<BotStatus> {
    let (name, playing) = app.bot().await?;
    Ok(BotStatus { name, playing })
}

#[tauri::command]
pub async fn bot_sign_in(app: State<'_, App>, token: String) -> Result<String> {
    app.sign_in(token.trim()).await
}

#[tauri::command]
pub async fn bot_sign_out(app: State<'_, App>) -> Result<()> {
    app.sign_out().await
}

#[tauri::command]
pub async fn bot_start<R: Runtime>(
    handle: AppHandle<R>,
    app: State<'_, App>,
    rules: BotRules,
) -> Result<()> {
    app.start_bot(handle, rules).await
}

#[tauri::command]
pub async fn bot_stop(app: State<'_, App>) -> Result<()> {
    app.stop_bot().await;
    Ok(())
}

#[tauri::command]
pub async fn bot_opponents(app: State<'_, App>) -> Result<Vec<OnlineBot>> {
    app.signed_in_bot().await?.online_bots().await
}

#[tauri::command]
pub async fn bot_challenge(
    app: State<'_, App>,
    opponent: String,
    minutes: u32,
    increment: u32,
    rated: bool,
) -> Result<()> {
    app.signed_in_bot().await?.challenge(&opponent, minutes, increment, rated).await
}
