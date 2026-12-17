//! Links to any page (ADR 0087): the window tells Rust where it is, so `hamster link` and Copy Link can name it, and
//! opening a link switches the profile when needed and shows the page. A link only ever navigates.

pub mod commands;
pub mod place;
pub mod url;

#[cfg(test)]
mod tests;

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use ts_rs::TS;

use crate::error::AppResult;
use crate::ipc::IpcMessage;
use crate::state::AppState;
use burrow_core::lock::MutexExt;
pub use place::{Link, Place};

#[cfg(not(debug_assertions))]
pub const SCHEME: &str = "finance-hamster";
#[cfg(debug_assertions)]
pub const SCHEME: &str = "finance-hamster-debug";

/// Where the window is, as it last said.
#[derive(Default)]
pub struct Here(Mutex<Option<(Place, String, String)>>);

impl Here {
    /// `filter` is the header's text; `title` names the page.
    pub fn set(&self, place: Place, filter: String, title: String) {
        *self.0.lock_unpoisoned() = Some((place, filter, title));
    }
}

/// The page shown, as a link and as Markdown for Hookmark.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct HereLink {
    pub url: String,
    pub title: String,
    /// `[title](url)`.
    pub markdown: String,
}

pub fn here(app: &AppHandle) -> Option<HereLink> {
    let (place, filter, title) = app.state::<Here>().0.lock_unpoisoned().clone()?;
    let link = Link {
        profile: app.state::<AppState>().profile_id(),
        place,
        filter,
    };
    let url = url::to_url(SCHEME, &link);
    Some(HereLink {
        markdown: markdown(&title, &url),
        url,
        title,
    })
}

/// `[title](url)`; brackets in the title become parentheses so the link stays one.
pub fn markdown(title: &str, url: &str) -> String {
    let shown = title.replace('[', "(").replace(']', ")");
    format!("[{shown}]({url})")
}

/// Opens a link: its profile first, when it isn't the open one, then its page. A link to a profile that is gone
/// says so and changes nothing.
pub fn open(app: &AppHandle, text: &str) -> AppResult<()> {
    let link = url::parse(SCHEME, text)?;
    crate::usage::record_command(app, crate::usage::LINK_OPEN, crate::usage::Via::Link);
    if link.profile != app.state::<AppState>().profile_id() {
        crate::profiles::switch::switch(app, &link.profile)?;
    }
    crate::launch::queue(
        app,
        IpcMessage::Open {
            place: link.place,
            filter: link.filter,
        },
    );
    Ok(())
}
