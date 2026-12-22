//! The owner's own shortcuts in `keybindings.json` through Burrow's `KeybindingsStore`:
//! `{ "commandId": "Mod+Shift+K" | null }`, null for a command without a shortcut. A command not listed keeps
//! its default. Hamster's rules sit on top: a shortcut needs ⌘, ⌃ or ⌥, must fit on a menu item, and a key
//! another command holds is refused unless it is reassigned.

use std::path::Path;
use std::sync::{LazyLock, Mutex};

use burrow_core::json_file::Loaded;
use burrow_core::keybindings::{KeyEdit, KeybindingsStore};
use burrow_core::keys::{Chord, KeyOverrides, binding_label};
use burrow_tauri::menu::{KeyRefusal, menu_accelerator};
use serde::Deserialize;

use super::{defaults, title};
use crate::error::{AppError, AppResult};

const FILE_NAME: &str = "keybindings.json";

/// Ids the commands had before they took the family's colon form (`go.today` → `go:today`).
const RENAMED: &[(&str, &str)] = &[
    ("edit.undo", "edit:undo"),
    ("edit.redo", "edit:redo"),
    ("go.today", "go:today"),
    ("go.subscriptions", "go:subscriptions"),
    ("go.statements", "go:statements"),
    ("go.documents", "go:documents"),
    ("go.review", "go:review"),
    ("go.back", "go:back"),
    ("go.forward", "go:forward"),
    ("palette.open", "palette:open"),
    ("statement.import", "statement:import"),
    ("document.add", "document:add"),
    ("subscription.new", "subscription:new"),
    ("filter.focus", "filter:focus"),
    ("settings.open", "app:settings"),
];

/// One change from the Shortcuts page, as `@burrow/ui`'s `ShortcutEdit` sends it. `taken_from` only says the
/// owner agreed to take the key from the commands holding it; which commands those are is read here.
#[derive(Debug, Deserialize)]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ShortcutEdit {
    Set {
        command: String,
        binding: String,
        taken_from: Vec<String>,
    },
    Clear {
        command: String,
    },
    Reset {
        command: String,
        taken_from: Vec<String>,
    },
}

/// The owner's shortcuts, on disk and in memory.
pub struct Keybindings {
    store: KeybindingsStore,
    /// Held from the check for a taken key to the save, so two edits never both take one key.
    editing: Mutex<()>,
}

static KEYBINDINGS: LazyLock<Keybindings> =
    LazyLock::new(|| Keybindings::open(&crate::config_dir()));

/// The owner's shortcuts in the app's config dir.
pub fn keybindings() -> &'static Keybindings {
    &KEYBINDINGS
}

fn known(id: &str) -> AppResult<()> {
    if defaults().knows(id) {
        Ok(())
    } else {
        Err(AppError::NotFound(crate::tr!(
            "No command {id}",
            "Kein Befehl {id}"
        )))
    }
}

/// A shortcut needs ⌘, ⌃ or ⌥ and one key, since Shift alone would take a typed letter, and it must fit on
/// a menu item, which ⌥ alone does not.
fn ensure_valid(binding: &str) -> AppResult<String> {
    let chord = Chord::parse(binding).ok_or(KeyRefusal::Unreadable)?;
    if !(chord.command || chord.control || chord.option) {
        return Err(AppError::InvalidInput(crate::tr!(
            "{} needs ⌘, ⌃ or ⌥ and one key",
            "{} braucht ⌘, ⌃ oder ⌥ und eine Taste",
            chord.label()
        )));
    }
    let stored = chord.binding();
    if menu_accelerator(&stored).is_none() {
        return Err(KeyRefusal::NotOnMenu(stored).into());
    }
    Ok(stored)
}

impl Keybindings {
    /// The overrides in `config_dir`, old ids carried over to their new names; a broken file is moved aside
    /// so the defaults still work.
    pub fn open(config_dir: &Path) -> Self {
        Self {
            store: KeybindingsStore::open(config_dir.join(FILE_NAME), RENAMED),
            editing: Mutex::new(()),
        }
    }

    /// Whether the file was broken and moved aside when the app opened it.
    pub fn moved_aside(&self) -> bool {
        matches!(self.store.loaded(), Loaded::MovedAside { .. })
    }

    /// The shortcut a command has now in stored form (`Mod+Shift+K`); None when it has none.
    pub fn effective(&self, id: &str) -> Option<String> {
        self.store.effective(id, defaults())
    }

    /// The owner's shortcuts by command id, null for a command they left without one.
    pub fn overrides(&self) -> KeyOverrides {
        self.store.overrides()
    }

    fn holder(&self, id: &str, binding: &str) -> Option<String> {
        self.store
            .holders(id, binding, defaults())
            .into_iter()
            .next()
    }

    fn ensure_free(&self, id: &str, binding: &str) -> AppResult<()> {
        match self.holder(id, binding) {
            Some(other) => Err(AppError::InvalidInput(crate::tr!(
                "{} is already used by {}",
                "{} ist schon „{}“ zugewiesen",
                binding_label(binding),
                title(&other).map_or(other.as_str(), |t| t.get())
            ))),
            None => Ok(()),
        }
    }

    fn apply(&self, edit: &KeyEdit) -> AppResult<()> {
        self.store.apply(edit, defaults())?;
        Ok(())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.editing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Applies one change from the Shortcuts page in one save.
    pub fn edit(&self, edit: &ShortcutEdit) -> AppResult<()> {
        match edit {
            ShortcutEdit::Set {
                command,
                binding,
                taken_from,
            } if taken_from.is_empty() => self.set(command, Some(binding)),
            ShortcutEdit::Set {
                command, binding, ..
            } => self.reassign(command, binding),
            ShortcutEdit::Clear { command } => self.set(command, None),
            ShortcutEdit::Reset {
                command,
                taken_from,
            } => match defaults().of(command) {
                Some(default) if !taken_from.is_empty() => self.reassign(command, default),
                _ => self.reset(command),
            },
        }
    }

    /// Gives `id` its own shortcut (None: no shortcut); refuses one another command already uses.
    fn set(&self, id: &str, binding: Option<&str>) -> AppResult<()> {
        known(id)?;
        let _editing = self.lock();
        let edit = match binding {
            Some(binding) => {
                let stored = ensure_valid(binding)?;
                self.ensure_free(id, &stored)?;
                KeyEdit::set(id, stored)
            }
            None => KeyEdit::clear(id),
        };
        self.apply(&edit)
    }

    /// Refuses a shortcut `id` can never have, before the page asks whether to take it from another command.
    pub fn check(&self, id: &str, binding: &str) -> AppResult<()> {
        known(id)?;
        ensure_valid(binding).map(drop)
    }

    /// Takes `binding` from the command that holds it and gives it to `id`, in one save.
    fn reassign(&self, id: &str, binding: &str) -> AppResult<()> {
        known(id)?;
        let _editing = self.lock();
        let stored = ensure_valid(binding)?;
        let holders = self.store.holders(id, &stored, defaults());
        self.apply(&KeyEdit::set(id, stored).taking_from(holders))
    }

    /// Back to the default shortcut; refuses when another command now uses it.
    fn reset(&self, id: &str) -> AppResult<()> {
        known(id)?;
        let _editing = self.lock();
        if let Some(default) = defaults().of(id) {
            self.ensure_free(id, default)?;
        }
        self.apply(&KeyEdit::reset(id))
    }
}

#[cfg(test)]
mod tests;
