//! One private JSON file on disk: atomic saves, defaults when missing, corrupt files moved aside.

use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::{AppError, AppResult};
use crate::tr;

/// Creates `dir` (and its parents) readable only by the user, and tightens an existing one:
/// the config dir holds the IPC socket and all data.
pub fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    if fs::metadata(dir)?.permissions().mode() & 0o077 != 0 {
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// A private JSON document on disk. Missing files load as `T::default()`; a file that cannot
/// be read or parsed is moved aside to `<name>.<timestamp>.corrupt` so data is never
/// silently lost.
pub struct JsonFile {
    path: PathBuf,
    /// Set when a broken file could not be moved aside; saving would overwrite it.
    poisoned: AtomicBool,
}

impl JsonFile {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            poisoned: AtomicBool::new(false),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load<T: DeserializeOwned + Default>(&self) -> T {
        let reason = match fs::read(&self.path) {
            Ok(raw) => match serde_json::from_slice(&raw) {
                Ok(value) => return value,
                Err(e) => format!("invalid JSON ({e})"),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return T::default(),
            Err(e) => format!("unreadable ({e})"),
        };
        self.quarantine(&reason);
        T::default()
    }

    fn quarantine(&self, reason: &str) {
        let backup = self.backup_path();
        match fs::rename(&self.path, &backup) {
            Ok(()) => log::warn!(
                "{} is {reason}; moved to {}",
                self.path.display(),
                backup.display()
            ),
            Err(e) => {
                log::error!(
                    "{} is {reason} and cannot be moved aside ({e}); it will not be saved over",
                    self.path.display()
                );
                self.poisoned.store(true, Ordering::Relaxed);
            }
        }
    }

    /// `<name>.<UTC yyyymmddTHHMMSS>.corrupt`, with a counter if that name is taken, so a
    /// later corruption never replaces an earlier backup.
    fn backup_path(&self) -> PathBuf {
        let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S");
        let mut backup = self.sibling(&format!("{stamp}.corrupt"));
        let mut n = 1;
        while backup.exists() {
            backup = self.sibling(&format!("{stamp}-{n}.corrupt"));
            n += 1;
        }
        backup
    }

    fn sibling(&self, suffix: &str) -> PathBuf {
        let mut name = self.path.file_name().unwrap_or_default().to_os_string();
        name.push(".");
        name.push(suffix);
        self.path.with_file_name(name)
    }

    /// Saves atomically (`write_private_file`); refuses while a broken file could not be moved aside.
    pub fn save<T: Serialize>(&self, value: &T) -> AppResult<()> {
        if self.poisoned.load(Ordering::Relaxed) {
            return Err(AppError::Io(tr!(
                "{} could not be read or moved aside, so it is not overwritten",
                "{} konnte weder gelesen noch beiseitegelegt werden und wird daher nicht überschrieben",
                self.path.display()
            )));
        }
        let json = serde_json::to_vec_pretty(value).map_err(std::io::Error::other)?;
        write_private_file(&self.path, &json)?;
        Ok(())
    }
}

/// Writes `bytes` to `path` readable only by the user: a 0600 temp file beside it, synced, then renamed over
/// it, so a crash leaves either the old file or the whole new one, never half of one. Creates the folder
/// and makes it private, so this is for the app's own folders only; a file the owner saves elsewhere goes
/// through `write_file_atomically`.
pub fn write_private_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        create_private_dir(dir)?;
    }
    write_file_atomically(path, bytes)
}

/// Writes `bytes` to `path` (0600) through a synced temp file beside it and a rename, leaving the folder as
/// it is. The temp file has a name of its own and is never an existing file, so two writers of one path
/// cannot share it and nothing else in the folder is overwritten.
pub fn write_file_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", uuid::Uuid::new_v4().simple()));
    let tmp = path.with_file_name(name);
    let written = write_synced(&tmp, bytes).and_then(|()| fs::rename(&tmp, path));
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

fn write_synced(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_config_dir;
    use serde::Deserialize;

    #[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
    struct Doc {
        items: Vec<String>,
    }

    fn doc(item: &str) -> Doc {
        Doc {
            items: vec![item.into()],
        }
    }

    fn backups(dir: &Path) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| {
                let name = p.file_name().unwrap().to_string_lossy();
                name.starts_with("doc.json.") && name.ends_with(".corrupt")
            })
            .collect();
        found.sort();
        found
    }

    fn chmod(path: &Path, mode: u32) {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    fn temp_files(dir: &Path) -> Vec<String> {
        let mut found: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".tmp"))
            .collect();
        found.sort();
        found
    }

    fn mode_of(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn missing_file_loads_default() {
        let dir = temp_config_dir();
        let file = JsonFile::new(dir.path().join("doc.json"));
        assert_eq!(file.load::<Doc>(), Doc::default());
        assert!(backups(dir.path()).is_empty());
    }

    #[test]
    fn saved_value_loads_back_and_creates_parent_dirs() {
        let dir = temp_config_dir();
        let file = JsonFile::new(dir.path().join("nested/doc.json"));
        file.save(&doc("a")).unwrap();
        assert_eq!(file.load::<Doc>(), doc("a"));
    }

    #[test]
    fn corrupt_file_loads_default_and_is_kept_as_backup() {
        let dir = temp_config_dir();
        let path = dir.path().join("doc.json");
        fs::write(&path, "{ not json").unwrap();

        assert_eq!(JsonFile::new(&path).load::<Doc>(), Doc::default());

        let found = backups(dir.path());
        assert_eq!(found.len(), 1);
        assert_eq!(fs::read_to_string(&found[0]).unwrap(), "{ not json");
        assert!(!path.exists());
    }

    #[test]
    fn backup_name_carries_a_utc_timestamp() {
        let dir = temp_config_dir();
        let path = dir.path().join("doc.json");
        fs::write(&path, "{ not json").unwrap();
        JsonFile::new(&path).load::<Doc>();

        let name = backups(dir.path())[0]
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let stamp = name
            .strip_prefix("doc.json.")
            .and_then(|s| s.strip_suffix(".corrupt"))
            .unwrap();
        assert!(
            chrono::NaiveDateTime::parse_from_str(stamp, "%Y%m%dT%H%M%S").is_ok(),
            "{name}"
        );
    }

    #[test]
    fn non_utf8_file_loads_default_and_keeps_the_original_bytes() {
        let dir = temp_config_dir();
        let path = dir.path().join("doc.json");
        fs::write(&path, [0xff, 0xfe]).unwrap();

        assert_eq!(JsonFile::new(&path).load::<Doc>(), Doc::default());

        assert!(!path.exists());
        let found = backups(dir.path());
        assert_eq!(found.len(), 1);
        assert_eq!(fs::read(&found[0]).unwrap(), vec![0xff, 0xfe]);
    }

    #[test]
    fn unreadable_file_is_moved_aside_and_the_next_save_writes_fresh() {
        let dir = temp_config_dir();
        let path = dir.path().join("doc.json");
        fs::write(&path, r#"{"items":["old"]}"#).unwrap();
        chmod(&path, 0o000);
        let file = JsonFile::new(&path);

        assert_eq!(file.load::<Doc>(), Doc::default());
        file.save(&doc("new")).unwrap();

        assert_eq!(file.load::<Doc>(), doc("new"));
        let found = backups(dir.path());
        assert_eq!(found.len(), 1);
        chmod(&found[0], 0o600);
        assert_eq!(
            fs::read_to_string(&found[0]).unwrap(),
            r#"{"items":["old"]}"#
        );
    }

    #[test]
    fn file_that_cannot_be_moved_aside_is_never_overwritten() {
        let dir = temp_config_dir();
        let path = dir.path().join("doc.json");
        fs::write(&path, r#"{"items":["old"]}"#).unwrap();
        chmod(&path, 0o000);
        chmod(dir.path(), 0o500);
        let file = JsonFile::new(&path);

        let loaded = file.load::<Doc>();
        let saved = file.save(&doc("new"));

        chmod(dir.path(), 0o700);
        chmod(&path, 0o600);
        assert_eq!(loaded, Doc::default());
        assert!(saved.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), r#"{"items":["old"]}"#);
    }

    #[test]
    fn second_corruption_keeps_the_first_backup() {
        let dir = temp_config_dir();
        let path = dir.path().join("doc.json");
        let file = JsonFile::new(&path);

        fs::write(&path, "first").unwrap();
        file.load::<Doc>();
        fs::write(&path, "second").unwrap();
        file.load::<Doc>();

        let mut contents: Vec<String> = backups(dir.path())
            .iter()
            .map(|p| fs::read_to_string(p).unwrap())
            .collect();
        contents.sort();
        assert_eq!(contents, vec!["first", "second"]);
    }

    #[test]
    fn save_leaves_no_temp_file_behind() {
        let dir = temp_config_dir();
        let file = JsonFile::new(dir.path().join("doc.json"));
        file.save(&Doc::default()).unwrap();

        assert!(dir.path().join("doc.json").exists());
        assert_eq!(temp_files(dir.path()), Vec::<String>::new());
    }

    #[test]
    fn saved_file_is_private_and_so_is_the_directory_it_creates() {
        let dir = temp_config_dir();
        let path = dir.path().join("nested/doc.json");
        JsonFile::new(&path).save(&Doc::default()).unwrap();

        assert_eq!(mode_of(&path), 0o600);
        assert_eq!(mode_of(path.parent().unwrap()), 0o700);
    }

    #[test]
    fn a_private_file_is_written_0600_in_a_0700_folder_it_creates() {
        let dir = temp_config_dir();
        let path = dir.path().join("docs/inbox/invoice.pdf");

        write_private_file(&path, b"%PDF demo").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"%PDF demo");
        assert_eq!(mode_of(&path), 0o600);
        assert_eq!(mode_of(path.parent().unwrap()), 0o700);
        assert_eq!(mode_of(&dir.path().join("docs")), 0o700);
    }

    #[test]
    fn a_private_file_replaces_an_existing_one_entirely_and_leaves_no_temp_file() {
        let dir = temp_config_dir();
        let path = dir.path().join("note.bin");
        write_private_file(&path, b"a much longer first version").unwrap();

        write_private_file(&path, b"short").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"short");
        assert_eq!(mode_of(&path), 0o600);
        assert_eq!(temp_files(dir.path()), Vec::<String>::new());
    }

    #[test]
    fn writing_atomically_leaves_the_folder_permissions_alone() {
        let dir = temp_config_dir();
        let open = dir.path().join("export");
        fs::create_dir(&open).unwrap();
        chmod(&open, 0o755);
        let path = open.join("report.pdf");

        write_file_atomically(&path, b"%PDF demo").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"%PDF demo");
        assert_eq!(mode_of(&path), 0o600);
        assert_eq!(mode_of(&open), 0o755);
        assert_eq!(temp_files(&open), Vec::<String>::new());
    }

    #[test]
    fn writing_atomically_replaces_an_existing_file_entirely() {
        let dir = temp_config_dir();
        let path = dir.path().join("report.pdf");
        fs::write(&path, b"a much longer first version").unwrap();

        write_file_atomically(&path, b"short").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"short");
        assert_eq!(mode_of(&path), 0o600);
    }

    #[test]
    fn writing_atomically_never_touches_a_file_named_like_the_old_temp_name() {
        let dir = temp_config_dir();
        let path = dir.path().join("report.pdf");
        let neighbour = dir.path().join("report.pdf.tmp");
        fs::write(&neighbour, b"someone else's file").unwrap();

        write_file_atomically(&path, b"new").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert_eq!(fs::read(&neighbour).unwrap(), b"someone else's file");
    }

    #[test]
    fn a_private_file_makes_an_open_folder_private() {
        let dir = temp_config_dir();
        let open = dir.path().join("open");
        fs::create_dir(&open).unwrap();
        chmod(&open, 0o755);

        write_private_file(&open.join("note.bin"), b"x").unwrap();

        assert_eq!(mode_of(&open), 0o700);
    }

    #[test]
    fn create_private_dir_makes_nested_dirs_private() {
        let dir = temp_config_dir();
        let nested = dir.path().join("a/b");
        create_private_dir(&nested).unwrap();

        assert_eq!(mode_of(&nested), 0o700);
        assert_eq!(mode_of(&dir.path().join("a")), 0o700);
    }

    #[test]
    fn create_private_dir_tightens_an_existing_open_dir() {
        let dir = temp_config_dir();
        let open = dir.path().join("open");
        fs::create_dir(&open).unwrap();
        chmod(&open, 0o755);

        create_private_dir(&open).unwrap();

        assert_eq!(mode_of(&open), 0o700);
    }
}
