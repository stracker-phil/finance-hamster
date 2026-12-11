//! Files the app keeps in its config folder.

pub mod picked;

use std::path::Path;

use burrow_core::fs::{create_private_dir, write_atomic};

/// Writes `bytes` to `path` (0600) atomically, creating its folder and making it private: for the app's own
/// folders only. A file the owner saves elsewhere goes through `write_file_atomically`.
pub fn write_private_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        create_private_dir(dir)?;
    }
    write_file_atomically(path, bytes)
}

/// Writes `bytes` to `path` (0600) atomically, leaving the folder as it is.
pub fn write_file_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_atomic(path, bytes, 0o600)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut found: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        found.sort();
        found
    }

    #[test]
    fn a_private_file_is_0600_in_new_0700_folders() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("data/nested/note.txt");

        write_private_file(&path, b"first").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"first");
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(&root.path().join("data")), 0o700);
        assert_eq!(mode(&root.path().join("data/nested")), 0o700);
    }

    #[test]
    fn writing_a_private_file_again_replaces_it_and_leaves_no_temp_file() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("data/note.txt");

        write_private_file(&path, b"first").unwrap();
        write_private_file(&path, b"second").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert_eq!(mode(&path), 0o600);
        assert_eq!(names(&root.path().join("data")), ["note.txt"]);
    }

    #[test]
    fn an_atomic_file_is_0600_and_its_folder_keeps_its_mode() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("shared");
        fs::create_dir(&folder).unwrap();
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
        let path = folder.join("export.csv");

        write_file_atomically(&path, b"a,b").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"a,b");
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(&folder), 0o755);
        assert_eq!(names(&folder), ["export.csv"]);
    }
}
