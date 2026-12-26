//! Keeps the access token of the Lichess bot out of ordinary files.

use std::sync::Mutex;

use movelight_core::{Error, Result};

pub trait Vault: Send + Sync {
    fn token(&self) -> Result<Option<String>>;
    fn set_token(&self, token: Option<&str>) -> Result<()>;
}

/// The place where the operating system keeps passwords.
pub struct Keychain;

impl Keychain {
    fn entry() -> Result<keyring::Entry> {
        keyring::Entry::new("Movelight", "lichess-bot").map_err(|error| problem(&error))
    }
}

fn problem(error: &keyring::Error) -> Error {
    Error::Refused(format!("The password store of your computer did not answer: {error}"))
}

impl Vault for Keychain {
    fn token(&self) -> Result<Option<String>> {
        match Self::entry()?.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(problem(&error)),
        }
    }

    fn set_token(&self, token: Option<&str>) -> Result<()> {
        let entry = Self::entry()?;
        let result = match token {
            Some(token) => entry.set_password(token),
            None => entry.delete_credential(),
        };
        match result {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(problem(&error)),
        }
    }
}

/// Forgets the token when the application ends. For tests.
#[derive(Default)]
pub struct Memory(Mutex<Option<String>>);

impl Vault for Memory {
    fn token(&self) -> Result<Option<String>> {
        Ok(self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone())
    }

    fn set_token(&self, token: Option<&str>) -> Result<()> {
        *self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) =
            token.map(str::to_owned);
        Ok(())
    }
}
