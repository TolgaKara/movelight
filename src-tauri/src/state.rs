//! What the commands work with.

use std::path::PathBuf;
use std::sync::Arc;

use movelight_core::book::Book;
use movelight_core::bot::{Bot, BotEvent, BotRules};
use movelight_core::coach::{Coach, LEVELS};
use movelight_core::import::{self, Addresses};
use movelight_core::puzzles::Puzzles;
use movelight_core::store::Store;
use movelight_core::{Error, Result};
use reqwest::Client;
use tauri::{AppHandle, Emitter, Runtime};
use tokio::sync::{Mutex, watch};

use crate::places::Places;
use crate::vault::Vault;

pub struct Training {
    pub puzzles: Puzzles,
    pub book: Book,
}

pub struct App {
    pub store: Store,
    pub coach: Coach,
    pub engine: PathBuf,
    pub client: Client,
    pub addresses: Addresses,
    /// Reviews use several processor cores, so they run one after another.
    pub reviewing: Mutex<()>,
    /// The message says why the data cannot be used.
    training: Result<Training, String>,
    vault: Box<dyn Vault>,
    bot: Mutex<Option<SignedIn>>,
}

struct SignedIn {
    bot: Arc<Bot>,
    /// Ends the bot. The receiver is gone when the bot has stopped.
    stop: watch::Sender<bool>,
}

impl App {
    pub fn new<R: Runtime>(
        app: &AppHandle<R>,
        places: &Places,
        store: Store,
        addresses: Addresses,
        vault: impl Vault + 'static,
    ) -> Self {
        let handle = app.clone();
        let engine = places.engine.clone();
        let coach = tauri::async_runtime::block_on(async {
            Coach::new(engine, move |event| send(&handle, "advice", &event))
        });
        let training = Puzzles::open(&places.data.join("puzzles.db")).and_then(|puzzles| {
            let book = Book::open(&places.data.join("book.db"))?;
            Ok(Training { puzzles, book })
        });
        Self {
            store,
            coach,
            engine: places.engine.clone(),
            client: import::client(),
            addresses,
            reviewing: Mutex::default(),
            training: training.map_err(|error| error.to_string()),
            vault: Box::new(vault),
            bot: Mutex::default(),
        }
    }

    pub fn training(&self) -> Result<&Training> {
        self.training.as_ref().map_err(|message| Error::Refused(message.clone()))
    }

    /// The name of the bot account, if there is one, and whether the bot is playing.
    pub async fn bot(&self) -> Result<(Option<String>, bool)> {
        let mut seat = self.bot.lock().await;
        if seat.is_none()
            && let Some(token) = self.vault.token()?
        {
            *seat = Some(self.sign_in_with(&token).await?);
        }
        Ok(seat.as_ref().map_or((None, false), |one| {
            (Some(one.bot.name.clone()), one.stop.receiver_count() > 0)
        }))
    }

    async fn sign_in_with(&self, token: &str) -> Result<SignedIn> {
        let bot = Bot::sign_in(self.client.clone(), &self.addresses.lichess, token).await?;
        Ok(SignedIn { bot: Arc::new(bot), stop: watch::Sender::new(true) })
    }

    /// Checks the account and remembers the token only if it belongs to a bot.
    pub async fn sign_in(&self, token: &str) -> Result<String> {
        let signed_in = self.sign_in_with(token).await?;
        self.vault.set_token(Some(token))?;
        let name = signed_in.bot.name.clone();
        let mut seat = self.bot.lock().await;
        if let Some(previous) = seat.replace(signed_in) {
            previous.stop.send_replace(true);
        }
        Ok(name)
    }

    pub async fn sign_out(&self) -> Result<()> {
        self.vault.set_token(None)?;
        if let Some(previous) = self.bot.lock().await.take() {
            previous.stop.send_replace(true);
        }
        Ok(())
    }

    pub async fn start_bot<R: Runtime>(
        &self,
        app: AppHandle<R>,
        rules: BotRules,
    ) -> Result<()> {
        let level = LEVELS
            .iter()
            .find(|level| level.id == rules.level && level.can_use_a_clock())
            .ok_or_else(|| Error::NotFound("The bot cannot play at this level.".into()))?;
        let seat = self.bot.lock().await;
        let signed_in = seat.as_ref().ok_or_else(signed_out)?;
        if signed_in.stop.receiver_count() > 0 {
            return Err(Error::Refused("The bot is already playing.".into()));
        }
        signed_in.stop.send_replace(false);
        let stopping = signed_in.stop.subscribe();
        let bot = Arc::clone(&signed_in.bot);
        let engine = self.engine.clone();
        tauri::async_runtime::spawn(async move {
            let report = |event: BotEvent| send(&app, "bot", &event);
            bot.run(&engine, level, rules, stopping, &report).await;
        });
        Ok(())
    }

    pub async fn stop_bot(&self) {
        if let Some(signed_in) = self.bot.lock().await.as_ref() {
            signed_in.stop.send_replace(true);
        }
    }

    pub async fn signed_in_bot(&self) -> Result<Arc<Bot>> {
        let seat = self.bot.lock().await;
        seat.as_ref().map(|one| Arc::clone(&one.bot)).ok_or_else(signed_out)
    }
}

fn signed_out() -> Error {
    Error::Refused("Connect a Lichess bot account first.".into())
}

pub fn send<R: Runtime>(
    app: &AppHandle<R>,
    event: &str,
    payload: &(impl serde::Serialize + Clone),
) {
    // This fails only while the window is closing, when nobody is listening any more.
    let _ = app.emit(event, payload.clone());
}
