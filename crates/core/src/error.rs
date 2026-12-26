use std::io;

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Every message is shown to the player, so each one says what happened in plain words.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("This position is not valid: {0}")]
    Position(String),
    #[error("{0} is not a legal move here")]
    IllegalMove(String),
    #[error("The chess engine stopped working: {0}")]
    Engine(String),
    #[error("The training data is missing or out of date: {0}")]
    Data(String),
    #[error("{0}")]
    Online(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Refused(String),
    #[error("Could not read or save your progress: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Could not read or write a file: {0}")]
    Io(#[from] io::Error),
    #[error("Could not read saved data: {0}")]
    Json(#[from] serde_json::Error),
}

/// The interface receives the message as plain text.
impl serde::Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        // The address can hold a user name, so it stays out of the message.
        let error = error.without_url();
        Self::Online(if error.is_timeout() {
            "The server took too long to answer. Try again in a moment.".into()
        } else if error.is_connect() {
            "Could not connect. Check your internet connection.".into()
        } else {
            format!("The connection failed: {error}")
        })
    }
}
