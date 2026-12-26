//! The desktop application: a window around `movelight-core`.

mod commands;
mod places;
mod state;
mod vault;

use movelight_core::import::Addresses;
use movelight_core::store::Store;
use tauri::{Builder, Context, Manager, Runtime};

pub use places::Places;
pub use state::App;
pub use vault::{Keychain, Memory, Vault};

pub fn run() {
    with_commands(tauri::Builder::default().plugin(tauri_plugin_opener::init()))
        .setup(|app| {
            let places = Places::of(app.handle())?;
            let store = Store::open(&places.progress)?;
            let addresses = Addresses::default();
            app.manage(App::new(app.handle(), &places, store, addresses, Keychain));
            Ok(())
        })
        .run(context())
        .expect("the window could not be opened");
}

/// The interface and the configuration, built into the program.
pub fn context<R: Runtime>() -> Context<R> {
    tauri::generate_context!()
}

/// Everything the interface can ask for.
pub fn with_commands<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        commands::overview,
        commands::save_settings,
        commands::ask_coach,
        commands::stop_coach,
        commands::new_game,
        commands::opponent_move,
        commands::judge_move,
        commands::book_page,
        commands::find_openings,
        commands::opening_line,
        commands::master_game,
        commands::themes,
        commands::next_puzzle,
        commands::puzzle,
        commands::answer_puzzle,
        commands::next_due,
        commands::answer_card,
        commands::start_ending,
        commands::finish_ending,
        commands::progress,
        commands::theme_results,
        commands::import_games,
        commands::games,
        commands::game,
        commands::unreviewed_games,
        commands::review_game,
        commands::mistake,
        commands::opening_results,
        commands::bot_status,
        commands::bot_sign_in,
        commands::bot_sign_out,
        commands::bot_start,
        commands::bot_stop,
        commands::bot_opponents,
        commands::bot_challenge,
    ])
}
