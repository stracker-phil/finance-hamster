//! Hamster's side of the single-instance socket (`burrow_core::ipc`): the messages another `hamster` process
//! can send, and the error it gets back. Burrow carries them, one JSON line per connection.

use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, ErrorKind};

/// How long either side waits for the other.
pub const TIMEOUT: Duration = Duration::from_secs(5);

/// Every request another process can make. Each CLI subcommand is one message; `remote::handle` dispatches
/// them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum IpcMessage {
    /// Another launch: bring the window to the front unless `hidden`.
    Activate {
        #[serde(default)]
        hidden: bool,
    },
    Error {
        message: String,
    },
    /// Shows the window; `focus` also brings it to the front.
    Show {
        focus: bool,
    },
    Hide,
    Quit,
    Status,
    /// Runs a bus command by id.
    Run {
        id: String,
    },
    /// The page the window shows, as a link (`hamster link`); `markdown` prints `[title](url)`.
    Link {
        #[serde(default)]
        markdown: bool,
    },
    /// Opens a link (`hamster open`, or macOS handing over a clicked one).
    OpenUrl {
        url: String,
    },
    /// A link's page, for the window to show once it listens.
    Open {
        place: crate::links::Place,
        filter: String,
    },
    /// `hamster profile …`; a switch restarts the app on that profile.
    Profile {
        request: crate::profiles::cli::ProfileRequest,
    },
    /// Runs JavaScript in a window (used by scripts/dev to drive the UI).
    #[cfg(debug_assertions)]
    Eval {
        js: String,
    },
}

impl IpcMessage {
    /// The variant name for logs; never the payload, because `Eval` carries script text.
    pub fn kind(&self) -> &'static str {
        match self {
            IpcMessage::Activate { .. } => "Activate",
            IpcMessage::Error { .. } => "Error",
            IpcMessage::Show { .. } => "Show",
            IpcMessage::Hide => "Hide",
            IpcMessage::Quit => "Quit",
            IpcMessage::Status => "Status",
            IpcMessage::Run { .. } => "Run",
            IpcMessage::Profile { .. } => "Profile",
            IpcMessage::Link { .. } => "Link",
            IpcMessage::OpenUrl { .. } => "OpenUrl",
            IpcMessage::Open { .. } => "Open",
            #[cfg(debug_assertions)]
            IpcMessage::Eval { .. } => "Eval",
        }
    }
}

/// Why a request failed, as its sender sees it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct IpcError {
    pub kind: ErrorKind,
    pub message: String,
}

impl IpcError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// The answer to a line that is no message this build knows.
    pub fn unknown_message() -> Self {
        Self::new(
            ErrorKind::InvalidInput,
            "The running Hamster does not know this request; it may be older than this command",
        )
    }
}

impl fmt::Display for IpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<AppError> for IpcError {
    fn from(e: AppError) -> Self {
        Self::new(e.kind(), e.to_string())
    }
}

/// What handling a message produced: a JSON result, or an error for the sender.
pub type HandlerResult = Result<serde_json::Value, IpcError>;

#[cfg(test)]
mod tests;
