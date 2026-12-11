//! `hamster profile …`: answered the same way by the running app and, when none runs, by the CLI itself.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, AppResult};

/// What `hamster profile` asks; profiles are addressed by name.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum ProfileRequest {
    List,
    Switch {
        name: String,
    },
    Add {
        name: String,
        switch: bool,
    },
    Rename {
        name: String,
        to: String,
    },
    /// Sent only after the owner typed the profile's name at the terminal.
    Delete {
        name: String,
    },
}

/// Applies `request` to `profiles.json`: `list` answers with every profile and the active id, read without
/// touching the file, the others with the profile they touched. A switch only names the profile the next launch
/// opens.
pub fn answer(root: &Path, request: &ProfileRequest) -> AppResult<Value> {
    match request {
        ProfileRequest::List => json(&super::peek(root)),
        ProfileRequest::Switch { name } => {
            let profile = super::named(&super::load(root), name)?;
            super::activate(root, &profile.id)?;
            json(&profile)
        }
        ProfileRequest::Add { name, switch } => {
            let profile = if *switch {
                super::create(root, name)?
            } else {
                super::add(root, name)?
            };
            json(&profile)
        }
        ProfileRequest::Rename { name, to } => {
            let profile = super::named(&super::load(root), name)?;
            let renamed = super::rename(root, &profile.id, to)?;
            json(&super::named(&renamed, to)?)
        }
        ProfileRequest::Delete { name } => {
            let profile = super::named(&super::load(root), name)?;
            let archive = super::delete(root, &profile.id)?;
            json(&Deleted { profile, archive })
        }
    }
}

/// Answers `request` when no app answers on the socket, under the instance lock, so an app launching
/// meanwhile cannot open the same folder; refuses while another process holds the lock. `list` only reads,
/// so it needs no lock.
pub fn answer_alone(root: &Path, request: &ProfileRequest) -> AppResult<Value> {
    if *request == ProfileRequest::List {
        return answer(root, request);
    }
    let Some(_lock) = crate::instance::lock(root)? else {
        return Err(AppError::InvalidInput(crate::tr!(
            "Hamster is starting or quitting; try again in a moment",
            "Hamster startet oder beendet sich gerade; versuch es gleich noch einmal"
        )));
    };
    answer(root, request)
}

/// Asks for the profile's name at the terminal before a delete, so no script or agent deletes one unattended;
/// exits unless the owner typed it exactly.
pub fn confirm_delete(root: &Path, name: &str) {
    use std::io::{BufRead, IsTerminal, Write};
    let Some(profile) = to_confirm(&super::peek(root), name) else {
        return;
    };
    if !std::io::stdin().is_terminal() {
        refuse("Deleting a profile asks for its name in a terminal");
    }
    eprint!(
        "This removes the profile {0} from Hamster and keeps its folder as a zip in the data folder.\nType {0} to delete it: ",
        profile.name
    );
    let _ = std::io::stderr().flush();
    let mut typed = String::new();
    if std::io::stdin().lock().read_line(&mut typed).is_err() || typed.trim() != profile.name {
        refuse("Not deleted: the name didn't match");
    }
}

/// The profile a delete of `name` would remove; None for an unknown or the active profile, which the request
/// itself refuses.
pub fn to_confirm(profiles: &super::Profiles, name: &str) -> Option<super::Profile> {
    super::named(profiles, name)
        .ok()
        .filter(|profile| profile.id != profiles.active)
}

fn refuse(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(2);
}

/// The answer to a delete: the profile that went and the zip that holds its folder.
#[derive(Serialize, Deserialize)]
pub struct Deleted {
    #[serde(flatten)]
    pub profile: super::Profile,
    pub archive: PathBuf,
}

fn json(value: &impl Serialize) -> AppResult<Value> {
    serde_json::to_value(value).map_err(AppError::from)
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;
