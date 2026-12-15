//! Files the app keeps in its config folder.

pub mod picked;

use std::path::Path;

use burrow_core::fs::{create_private_dir, write_atomic};

/// A file of the owner's that was broken and moved aside, so its contents start over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovedAside {
    Profiles,
    Settings,
    Shortcuts,
}

/// What the window tells the owner about a file moved aside.
pub fn moved_aside_notice(file: MovedAside) -> String {
    match file {
        MovedAside::Profiles => crate::tr!(
            "The list of profiles couldn't be read and was set aside; the profiles were found again, under new names.",
            "Die Liste der Profile war nicht lesbar und wurde beiseitegelegt; die Profile wurden wiedergefunden, mit neuen Namen."
        ),
        MovedAside::Settings => crate::tr!(
            "The settings couldn't be read and were set aside; they are back at their defaults.",
            "Die Einstellungen waren nicht lesbar und wurden beiseitegelegt; sie sind wieder auf ihren Standardwerten."
        ),
        MovedAside::Shortcuts => crate::tr!(
            "Your shortcuts couldn't be read and were set aside; the default shortcuts apply again.",
            "Deine Kurzbefehle waren nicht lesbar und wurden beiseitegelegt; es gelten wieder die Standard-Kurzbefehle."
        ),
    }
}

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
    fn each_moved_aside_notice_reads_in_both_languages_and_differs_from_the_others() {
        use crate::i18n::with_lang;
        use crate::settings::Language;
        let files = [
            MovedAside::Profiles,
            MovedAside::Settings,
            MovedAside::Shortcuts,
        ];
        for language in [Language::En, Language::De] {
            let texts: Vec<String> = files
                .iter()
                .map(|file| with_lang(language, || moved_aside_notice(*file)))
                .collect();
            for (file, text) in files.iter().zip(&texts) {
                assert!(!text.is_empty(), "{file:?} {language:?}");
            }
            let mut distinct = texts.clone();
            distinct.sort();
            distinct.dedup();
            assert_eq!(distinct.len(), files.len(), "{language:?}");
        }
        for file in files {
            let english = with_lang(Language::En, || moved_aside_notice(file));
            let german = with_lang(Language::De, || moved_aside_notice(file));
            assert_ne!(english, german, "{file:?}");
        }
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
