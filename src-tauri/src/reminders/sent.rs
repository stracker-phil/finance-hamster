//! The reminders already told, in `reminders.json` beside the database. Not journaled: it records
//! notifications, not the owner's data.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use chrono::TimeDelta;
use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use burrow_core::json_file::JsonFile;

pub const FILE_NAME: &str = "reminders.json";

#[derive(Serialize, Deserialize, Default, Debug, PartialEq, Eq)]
pub struct Told {
    /// The keys of reminders told once.
    pub sent: BTreeSet<String>,
    /// When a repeating reminder was last told, by key, as seconds of local time.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub last: BTreeMap<String, i64>,
}

impl Told {
    /// Whether a reminder told once (`every` None) or repeating may be told at `stamp`, in local seconds.
    pub fn may_tell(&self, key: &str, every: Option<TimeDelta>, stamp: i64) -> bool {
        match every {
            None => !self.sent.contains(key),
            Some(every) => self
                .last
                .get(key)
                .is_none_or(|&last| stamp - last >= every.num_seconds()),
        }
    }

    pub fn record(&mut self, key: &str, every: Option<TimeDelta>, stamp: i64) {
        match every {
            None => {
                self.sent.insert(key.to_string());
            }
            Some(_) => {
                self.last.insert(key.to_string(), stamp);
            }
        }
    }
}

fn file(config_dir: &Path) -> JsonFile {
    JsonFile::new(config_dir.join(FILE_NAME))
}

/// What was told so far; nothing when the file is missing, and a broken file is moved aside.
pub fn load(config_dir: &Path) -> Told {
    file(config_dir).load::<Told>()
}

pub fn save(config_dir: &Path, told: &Told) -> AppResult<()> {
    Ok(file(config_dir).save(told)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_config_dir;

    fn told(items: &[&str]) -> Told {
        Told {
            sent: items.iter().map(|k| (*k).to_string()).collect(),
            last: BTreeMap::new(),
        }
    }

    fn written_json(dir: &tempfile::TempDir) -> serde_json::Value {
        let text = std::fs::read_to_string(dir.path().join(FILE_NAME)).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn a_missing_file_has_told_nothing() {
        let dir = temp_config_dir();
        assert_eq!(load(dir.path()), Told::default());
    }

    #[test]
    fn an_unreadable_file_has_told_nothing() {
        for (content, why) in [
            ("not json at all", "garbage"),
            ("", "empty"),
            (r#"{"sent": 3}"#, "wrong shape"),
        ] {
            let dir = temp_config_dir();
            std::fs::write(dir.path().join(FILE_NAME), content).unwrap();

            assert_eq!(load(dir.path()), Told::default(), "{why}");
        }
    }

    #[test]
    fn a_broken_file_is_kept_beside_the_new_one_as_a_corrupt_copy() {
        let dir = temp_config_dir();
        std::fs::write(dir.path().join(FILE_NAME), "not json at all").unwrap();

        assert_eq!(load(dir.path()), Told::default());

        assert!(!dir.path().join(FILE_NAME).exists());
        let kept: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| {
                let name = p.file_name().unwrap().to_string_lossy();
                name.starts_with("reminders.json.") && name.ends_with(".corrupt")
            })
            .collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(
            std::fs::read_to_string(&kept[0]).unwrap(),
            "not json at all"
        );
    }

    #[test]
    fn saving_after_a_broken_file_starts_a_fresh_one() {
        let dir = temp_config_dir();
        std::fs::write(dir.path().join(FILE_NAME), "not json at all").unwrap();
        assert_eq!(load(dir.path()), Told::default());

        save(dir.path(), &told(&["filing:2025"])).unwrap();

        assert_eq!(load(dir.path()), told(&["filing:2025"]));
    }

    #[test]
    fn the_saved_file_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_config_dir();
        save(dir.path(), &told(&["filing:2025"])).unwrap();

        let mode = std::fs::metadata(dir.path().join(FILE_NAME))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_file_that_can_be_neither_read_nor_moved_aside_is_not_overwritten() {
        use crate::error::ErrorKind;
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_config_dir();
        let path = dir.path().join(FILE_NAME);
        std::fs::write(&path, r#"{"sent":["filing:2025"]}"#).unwrap();
        let set = |file: u32, folder: u32| {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(file)).unwrap();
            std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(folder)).unwrap();
        };
        set(0o000, 0o500);

        let loaded = load(dir.path());
        let saved = save(dir.path(), &told(&["other"]));

        set(0o600, 0o700);
        assert_eq!(loaded, Told::default());
        assert_eq!(saved.unwrap_err().kind(), ErrorKind::Io);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            r#"{"sent":["filing:2025"]}"#
        );
    }

    #[test]
    fn saved_keys_load_again() {
        let dir = temp_config_dir();
        let saved = told(&["renewal:s1:2026-11-16", "filing:2025"]);

        save(dir.path(), &saved).unwrap();

        assert_eq!(load(dir.path()), saved);
    }

    #[test]
    fn saving_replaces_the_keys_told_before() {
        let dir = temp_config_dir();
        save(dir.path(), &told(&["a", "b"])).unwrap();
        save(dir.path(), &told(&["c"])).unwrap();

        assert_eq!(load(dir.path()), told(&["c"]));
    }

    #[test]
    fn the_keys_are_kept_in_reminders_json_under_sent() {
        let dir = temp_config_dir();
        save(dir.path(), &told(&["filing:2025"])).unwrap();

        assert_eq!(
            written_json(&dir),
            serde_json::json!({ "sent": ["filing:2025"] })
        );
    }

    #[test]
    fn the_last_times_of_repeating_reminders_are_kept_under_last_and_load_again() {
        let dir = temp_config_dir();
        let saved = Told {
            sent: told(&["filing:2025"]).sent,
            last: BTreeMap::from([("month:2026-11".to_string(), 1_796_634_000)]),
        };

        save(dir.path(), &saved).unwrap();

        assert_eq!(
            written_json(&dir),
            serde_json::json!({
                "sent": ["filing:2025"],
                "last": { "month:2026-11": 1_796_634_000 }
            })
        );
        assert_eq!(load(dir.path()), saved);
    }

    #[test]
    fn an_old_file_with_only_sent_loads_with_no_last_times() {
        let dir = temp_config_dir();
        std::fs::write(dir.path().join(FILE_NAME), r#"{"sent": ["filing:2025"]}"#).unwrap();

        assert_eq!(load(dir.path()), told(&["filing:2025"]));
    }
}
