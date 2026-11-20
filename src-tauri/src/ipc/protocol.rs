//! The wire format: one JSON line per connection, a bare `IpcMessage` (one-way) or an `IpcRequest` answered
//! with an `IpcReply`.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, ErrorKind};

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

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct IpcRequest {
    pub id: String,
    pub message: IpcMessage,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct IpcReply {
    pub id: String,
    pub ok: bool,
    pub result: serde_json::Value,
    pub error: Option<IpcError>,
}

impl IpcReply {
    pub(super) fn new(id: String, outcome: HandlerResult) -> Self {
        match outcome {
            Ok(result) => Self {
                id,
                ok: true,
                result,
                error: None,
            },
            Err(error) => Self {
                id,
                ok: false,
                result: serde_json::Value::Null,
                error: Some(error),
            },
        }
    }

    pub fn into_result(self) -> HandlerResult {
        if self.ok {
            Ok(self.result)
        } else {
            Err(self
                .error
                .unwrap_or_else(|| IpcError::new(ErrorKind::Io, "The request failed")))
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
}

impl From<AppError> for IpcError {
    fn from(e: AppError) -> Self {
        Self::new(e.kind(), e.to_string())
    }
}

/// What handling a message produced: a JSON result, or an error for the sender.
pub type HandlerResult = Result<serde_json::Value, IpcError>;

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Incoming {
    Request(IpcRequest),
    OneWay(IpcMessage),
}

/// The answer to a one-way message.
pub(super) const ACK: &str = "ok";
/// Longer lines get no answer.
pub const MAX_MESSAGE_BYTES: u64 = 64 * 1024;
/// How long either side waits for the other.
pub(super) const CLIENT_TIMEOUT: Duration = Duration::from_secs(5);
