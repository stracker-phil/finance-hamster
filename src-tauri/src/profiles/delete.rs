//! Deleting a profile packs its folder into a zip beside the other profile folders, so nothing is lost by
//! accident (ADR 0111).

use std::path::{Path, PathBuf};

use super::{FOLDER, dir, file, load, not_found};
use crate::error::{AppError, AppResult};
use crate::tr;

/// Archives the profile `id` as `<name>-<id>-<n>.zip` in `profiles/` and removes it and its folder; the
/// profile the app opens can't go. Answers the archive's path.
pub fn delete(root: &Path, id: &str) -> AppResult<PathBuf> {
    let mut profiles = load(root);
    let profile = profiles
        .profiles
        .iter()
        .find(|p| p.id == id)
        .cloned()
        .ok_or_else(not_found)?;
    if profiles.active == id {
        let name = &profile.name;
        return Err(AppError::InvalidInput(tr!(
            "{name} is the active profile; switch to another one first",
            "{name} ist das aktive Profil; wechsle zuerst zu einem anderen"
        )));
    }
    let folder = dir(root, id);
    let zip = archive_path(root, &profile.name, id);
    crate::platform::archive::zip_folder(&folder, &zip)?;
    profiles.profiles.retain(|p| p.id != id);
    file(root).save(&profiles)?;
    std::fs::remove_dir_all(&folder)?;
    Ok(zip)
}

/// The first free `<name>-<id>-<n>.zip`, the name kept readable but safe as a file name.
fn archive_path(root: &Path, name: &str, id: &str) -> PathBuf {
    let readable: String = name
        .chars()
        .map(|c| match c {
            '/' | ':' | '\\' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    let mut n = 1;
    loop {
        let path = root.join(FOLDER).join(format!("{readable}-{id}-{n}.zip"));
        if !path.exists() {
            return path;
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorKind;
    use crate::profiles::{add, open};
    use crate::test_support::temp_config_dir;
    use std::os::unix::fs::PermissionsExt;

    fn zip_entries(zip: &Path) -> Vec<String> {
        let out = std::process::Command::new("/usr/bin/unzip")
            .arg("-Z1")
            .arg(zip)
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn setup() -> (tempfile::TempDir, String) {
        let dir = temp_config_dir();
        let active = open(dir.path(), "Demo").unwrap();
        (dir, active.id)
    }

    fn add_with_file(root: &Path, name: &str) -> crate::profiles::Profile {
        let profile = add(root, name).unwrap();
        std::fs::write(dir(root, &profile.id).join("journal.jsonl"), "entry").unwrap();
        profile
    }

    #[test]
    fn deleting_archives_the_folder_removes_the_profile_and_answers_the_zip_path() {
        let (tmp, demo) = setup();
        let root = tmp.path();
        let alex = add_with_file(root, "Alex");
        let casey = add(root, "Casey").unwrap();

        let zip = delete(root, &alex.id).unwrap();

        assert_eq!(
            zip,
            root.join("profiles")
                .join(format!("Alex-{}-1.zip", alex.id))
        );
        let entries = zip_entries(&zip);
        assert!(
            entries.contains(&format!("{}/journal.jsonl", alex.id)),
            "{entries:?}"
        );
        assert!(!dir(root, &alex.id).exists());
        let saved = load(root);
        assert_eq!(saved.active, demo);
        assert_eq!(
            saved
                .profiles
                .iter()
                .map(|p| p.id.clone())
                .collect::<Vec<_>>(),
            [demo, casey.id.clone()]
        );
        assert!(dir(root, &casey.id).is_dir());
    }

    #[test]
    fn the_archive_is_readable_by_the_owner_only() {
        let (tmp, _) = setup();
        let alex = add(tmp.path(), "Alex").unwrap();

        let zip = delete(tmp.path(), &alex.id).unwrap();

        assert_eq!(
            std::fs::metadata(zip).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn the_archive_counter_takes_the_first_free_number() {
        let (tmp, _) = setup();
        let root = tmp.path();
        let alex = add(root, "Alex").unwrap();
        let taken = root
            .join("profiles")
            .join(format!("Alex-{}-1.zip", alex.id));
        std::fs::write(&taken, "earlier archive").unwrap();

        let zip = delete(root, &alex.id).unwrap();

        assert_eq!(
            zip,
            root.join("profiles")
                .join(format!("Alex-{}-2.zip", alex.id))
        );
        assert_eq!(std::fs::read_to_string(taken).unwrap(), "earlier archive");
    }

    #[test]
    fn slashes_colons_backslashes_and_control_characters_in_the_name_become_dashes() {
        let (tmp, _) = setup();
        let root = tmp.path();
        let odd = add(root, "a/b:c\\d\te").unwrap();

        let zip = delete(root, &odd.id).unwrap();

        assert_eq!(
            zip.file_name().unwrap().to_str().unwrap(),
            format!("a-b-c-d-e-{}-1.zip", odd.id)
        );
        assert!(zip.is_file());
    }

    #[test]
    fn the_active_profile_is_refused_and_nothing_changes() {
        let (tmp, demo) = setup();
        let root = tmp.path();
        add(root, "Alex").unwrap();
        let before = load(root);

        let err = delete(root, &demo).unwrap_err();

        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert_eq!(load(root), before);
        assert!(dir(root, &demo).is_dir());
        let zips = std::fs::read_dir(root.join("profiles"))
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|x| x == "zip")
            })
            .count();
        assert_eq!(zips, 0);
    }

    #[test]
    fn an_unknown_id_is_not_found_and_nothing_changes() {
        let (tmp, _) = setup();
        let before = load(tmp.path());

        let err = delete(tmp.path(), "nope").unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
        assert_eq!(load(tmp.path()), before);
    }
}
