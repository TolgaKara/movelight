//! Wins an endgame in the real window, which stays invisible. The tests in `e2e` replace
//! Tauri, so only this check covers its part: the permissions of the window, the content
//! security policy, the way commands and events travel, and the sound.
//!
//!     pnpm test:window

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use movelight::{App, Memory, Places, context, with_commands};
use movelight_core::import::Addresses;
use movelight_core::store::{Store, now};
use tauri::utils::config::BackgroundThrottlingPolicy;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager};

const PATIENCE: Duration = Duration::from_secs(60);
/// Of 1, the loudest sound that a speaker can play without distortion.
const AUDIBLE: f32 = 0.5;

fn main() {
    let mut context = context();
    for window in &mut context.config_mut().app.windows {
        window.visible = false;
        window.focus = false;
        // Hidden pages would run in slow motion otherwise.
        window.background_throttling = Some(BackgroundThrottlingPolicy::Disabled);
    }
    with_commands(tauri::Builder::default().plugin(tauri_plugin_opener::init()))
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let places = Places::of(app.handle())?;
            let store = Store::in_memory()?;
            let addresses = Addresses::default();
            app.manage(App::new(
                app.handle(),
                &places,
                store,
                addresses,
                Memory::default(),
            ));
            let handle = app.handle().clone();
            thread::spawn(move || wait_for_checkmate(&handle));
            Ok(())
        })
        .on_page_load(|webview, page| {
            if page.event() == PageLoadEvent::Finished {
                webview.eval(include_str!("window_check.js")).expect("scripts should run");
            }
        })
        .run(context)
        .expect("the window should open");
}

/// Winning an endgame is the first thing that the script leaves behind in the progress.
fn wait_for_checkmate(app: &AppHandle) {
    if let Err(problem) = app.state::<App>().training() {
        eprintln!("{problem}");
        return app.exit(1);
    }
    let started = Instant::now();
    while started.elapsed() < PATIENCE {
        let progress = app.state::<App>().store.progress(now());
        let endings = progress.expect("the progress should be readable").endings;
        if let Some(record) = endings.iter().find(|record| record.won > 0) {
            let seconds = started.elapsed().as_secs();
            let loudest: f32 = ask(app, "window.loudest").parse().unwrap_or_default();
            println!("{:?} won in {seconds} seconds. Volume: {loudest}.", record.ending);
            return app.exit(i32::from(loudest < AUDIBLE));
        }
        thread::sleep(Duration::from_millis(100));
    }
    eprintln!("The window did not get as far as checkmate. It shows:");
    eprintln!("{}", ask(app, "document.body.innerText"));
    app.exit(1);
}

/// Evaluates an expression in the window and returns the result as JSON.
fn ask(app: &AppHandle, expression: &str) -> String {
    let (answer, text) = mpsc::channel();
    let window = app.get_webview_window("main").expect("the window should exist");
    window
        .eval_with_callback(expression, move |text| {
            let _ = answer.send(text);
        })
        .expect("scripts should run");
    text.recv_timeout(Duration::from_secs(5)).unwrap_or_default()
}
