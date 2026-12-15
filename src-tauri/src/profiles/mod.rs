//! Profiles: each person's data in its own folder under `profiles/`, listed in `profiles.json` in the app
//! folder. The app opens the active profile at launch and switches to another in place (ADR 0061).

pub mod cli;
pub mod commands;
mod delete;
pub mod switch;

pub use delete::delete;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::tr;
use burrow_core::fs::create_private_dir;
use burrow_core::json_file::{JsonFile, Loaded};

pub const FILE_NAME: &str = "profiles.json";
pub const FOLDER: &str = "profiles";

/// What belonged to the one person before profiles existed; the first profile takes it over. The lock, the
/// socket, the shortcuts and the app-wide half of the settings stay in the app folder.
const PROFILE_DATA: [&str; 9] = [
    crate::db::FILE_NAME,
    "hamster.sqlite-wal",
    "hamster.sqlite-shm",
    crate::db::journal::FILE_NAME,
    "docs",
    "statements",
    "snapshots",
    "rules",
    "reminders.json",
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct Profile {
    /// Also the name of its folder.
    pub id: String,
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct Profiles {
    /// The id of the profile the app opens.
    pub active: String,
    /// In the order they were made.
    pub profiles: Vec<Profile>,
}

/// The profile `open` opened.
pub struct Active {
    pub id: String,
    pub dir: PathBuf,
    /// The profile made first; only that one gets the debug build's demo data.
    pub first: bool,
    /// `profiles.json` was broken and moved aside: the list was rebuilt from the folders, without its names.
    pub list_moved_aside: bool,
}

/// Whether `id` is the profile made first.
pub fn is_first(root: &Path, id: &str) -> bool {
    load(root).profiles.first().is_some_and(|p| p.id == id)
}

pub fn dir(root: &Path, id: &str) -> PathBuf {
    root.join(FOLDER).join(id)
}

fn file(root: &Path) -> JsonFile {
    JsonFile::new(root.join(FILE_NAME))
}

/// The name of the first profile, and of the folders a lost list is rebuilt from.
pub fn default_name() -> String {
    tr!("My Profile", "Mein Profil")
}

/// The list in `profiles.json`; one that is gone or lists nothing is rebuilt from the profile folders first,
/// so no change saves a short list over the data.
pub fn load(root: &Path) -> Profiles {
    load_naming(root, &default_name()).0
}

/// The list, and whether a broken `profiles.json` was moved aside on the way.
fn load_naming(root: &Path, first_name: &str) -> (Profiles, bool) {
    let (stored, loaded) = file(root).load_reported::<Profiles>();
    let moved_aside = matches!(loaded, Loaded::MovedAside { .. });
    let profiles = stored.unwrap_or_default();
    if !profiles.profiles.is_empty() {
        return (profiles, moved_aside);
    }
    let profiles = match relist_folders(root, first_name) {
        Ok(Some(found)) => found,
        Ok(None) => profiles,
        Err(e) => {
            log::warn!("Cannot rebuild {FILE_NAME}: {:?}", e.kind());
            profiles
        }
    };
    (profiles, moved_aside)
}

/// The list as `profiles.json` holds it, read without moving a broken file aside or rebuilding a lost one:
/// for the CLI's `list`, which may run beside the app that owns the file.
pub fn peek(root: &Path) -> Profiles {
    std::fs::read_to_string(root.join(FILE_NAME))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

/// Opens the active profile, creating its folder; an unknown active id falls back to the first profile.
pub fn open(root: &Path, first_name: &str) -> AppResult<Active> {
    let (mut profiles, list_moved_aside) = load_naming(root, first_name);
    if profiles.profiles.is_empty() {
        profiles = adopt_existing_data(root, first_name)?;
    } else if !profiles.profiles.iter().any(|p| p.id == profiles.active) {
        profiles.active = profiles.profiles[0].id.clone();
        file(root).save(&profiles)?;
    }
    let dir = dir(root, &profiles.active);
    create_private_dir(&dir)?;
    Ok(Active {
        first: profiles.profiles[0].id == profiles.active,
        id: profiles.active,
        dir,
        list_moved_aside,
    })
}

/// The list rebuilt from the profile folders that hold a database, for a `profiles.json` that is gone or
/// was moved aside as broken: the data must not vanish behind a new empty profile. The names are lost, so
/// the folders are called `first_name`, `first_name 2`, … in the order they were made, and the one used
/// last is the active one. None when no folder holds a database.
fn relist_folders(root: &Path, first_name: &str) -> AppResult<Option<Profiles>> {
    let Ok(entries) = std::fs::read_dir(root.join(FOLDER)) else {
        return Ok(None);
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let Ok(meta) = entry.path().join(crate::db::FILE_NAME).metadata() else {
            continue;
        };
        let Some(id) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let made = meta.created().unwrap_or(std::time::UNIX_EPOCH);
        let used = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
        found.push((made, used, id));
    }
    if found.is_empty() {
        return Ok(None);
    }
    found.sort();
    let active = found
        .iter()
        .max_by_key(|(_, used, _)| *used)
        .map(|(_, _, id)| id.clone())
        .unwrap_or_default();
    let profiles = Profiles {
        active,
        profiles: found
            .into_iter()
            .enumerate()
            .map(|(i, (_, _, id))| Profile {
                id,
                name: match i {
                    0 => first_name.to_string(),
                    _ => format!("{first_name} {}", i + 1),
                },
            })
            .collect(),
    };
    log::warn!(
        "{FILE_NAME} listed no profile; rebuilt it from {} profile folder(s)",
        profiles.profiles.len()
    );
    file(root).save(&profiles)?;
    Ok(Some(profiles))
}

/// Makes the first profile, named `first_name`, from the data in `root`.
fn adopt_existing_data(root: &Path, first_name: &str) -> AppResult<Profiles> {
    let first = new_profile(first_name);
    move_into(root, &dir(root, &first.id))?;
    let profiles = Profiles {
        active: first.id.clone(),
        profiles: vec![first],
    };
    file(root).save(&profiles)?;
    Ok(profiles)
}

fn new_profile(name: &str) -> Profile {
    Profile {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.to_string(),
    }
}

/// Moves the one person's data from `root` into `target`; the app's own settings stay and are copied, as
/// each folder keeps only its half of them.
fn move_into(root: &Path, target: &Path) -> AppResult<()> {
    create_private_dir(target)?;
    for name in PROFILE_DATA {
        let from = root.join(name);
        if from.exists() {
            std::fs::rename(&from, target.join(name))?;
        }
    }
    let settings = root.join(crate::settings::FILE_NAME);
    if settings.exists() {
        std::fs::copy(&settings, target.join(crate::settings::FILE_NAME))?;
    }
    Ok(())
}

fn valid_name(name: &str, profiles: &Profiles, except: Option<&str>) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::InvalidInput(tr!(
            "A profile needs a name",
            "Ein Profil braucht einen Namen"
        )));
    }
    let wanted = name.to_lowercase();
    let taken = profiles
        .profiles
        .iter()
        .filter(|p| Some(p.id.as_str()) != except)
        .any(|p| p.name.to_lowercase() == wanted);
    if taken {
        return Err(AppError::InvalidInput(tr!(
            "There is already a profile named {name}",
            "Es gibt schon ein Profil namens {name}"
        )));
    }
    Ok(name.to_string())
}

/// Adds an empty profile with its own folder and makes it the one the next launch opens.
pub fn create(root: &Path, name: &str) -> AppResult<Profile> {
    insert(root, name, true)
}

/// Adds an empty profile with its own folder; the active profile stays.
pub fn add(root: &Path, name: &str) -> AppResult<Profile> {
    insert(root, name, false)
}

fn insert(root: &Path, name: &str, activate: bool) -> AppResult<Profile> {
    let mut profiles = load(root);
    let profile = new_profile(&valid_name(name, &profiles, None)?);
    create_private_dir(&dir(root, &profile.id))?;
    if activate {
        profiles.active = profile.id.clone();
    }
    profiles.profiles.push(profile.clone());
    file(root).save(&profiles)?;
    Ok(profile)
}

/// The profile called `name`, ignoring case and surrounding space.
pub fn named(profiles: &Profiles, name: &str) -> AppResult<Profile> {
    let wanted = name.trim().to_lowercase();
    profiles
        .profiles
        .iter()
        .find(|p| p.name.to_lowercase() == wanted)
        .cloned()
        .ok_or_else(|| {
            let name = name.trim();
            AppError::NotFound(tr!(
                "There is no profile named {name}",
                "Es gibt kein Profil namens {name}"
            ))
        })
}

/// Makes `id` the profile the next launch opens.
pub fn activate(root: &Path, id: &str) -> AppResult<()> {
    let mut profiles = load(root);
    if !profiles.profiles.iter().any(|p| p.id == id) {
        return Err(not_found());
    }
    profiles.active = id.to_string();
    Ok(file(root).save(&profiles)?)
}

pub fn rename(root: &Path, id: &str, name: &str) -> AppResult<Profiles> {
    let mut profiles = load(root);
    let name = valid_name(name, &profiles, Some(id))?;
    let profile = profiles
        .profiles
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or_else(not_found)?;
    profile.name = name;
    file(root).save(&profiles)?;
    Ok(profiles)
}

fn not_found() -> AppError {
    AppError::NotFound(tr!(
        "This profile no longer exists",
        "Dieses Profil gibt es nicht mehr"
    ))
}

#[cfg(test)]
mod tests;
