//! Zip archives through macOS's `ditto`, which keeps file dates and permissions.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use burrow_core::process::Run;

use crate::error::{AppError, AppResult};

/// A profile folder holds its PDFs; a large one takes a while to pack.
const DITTO_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// Packs `folder`, under its own name, into a new zip file at `zip` that only the owner can read; a failed run
/// leaves no file behind.
pub fn zip_folder(folder: &Path, zip: &Path) -> AppResult<()> {
    if let Err(e) = run_ditto(folder, zip) {
        let _ = std::fs::remove_file(zip);
        return Err(e);
    }
    std::fs::set_permissions(zip, std::fs::Permissions::from_mode(0o600))?;
    Ok(())
}

fn run_ditto(folder: &Path, zip: &Path) -> AppResult<()> {
    let output = Run::program("/usr/bin/ditto")
        .args(["-c", "-k", "--sequesterRsrc", "--keepParent"])
        .args([folder, zip])
        .timeout(DITTO_TIMEOUT)
        .run()?;
    if output.success {
        return Ok(());
    }
    Err(AppError::Io(format!(
        "ditto couldn't archive {} (exit {:?})",
        folder.display(),
        output.code
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_packed_into_a_zip_only_the_owner_can_read() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("demo-profile");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("invoice.txt"), "demo").unwrap();
        let zip = dir.path().join("demo-profile.zip");

        zip_folder(&folder, &zip).unwrap();

        let meta = std::fs::metadata(&zip).unwrap();
        assert!(meta.len() > 0);
        assert_eq!(meta.permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn a_missing_folder_fails_and_leaves_no_zip_behind() {
        let dir = tempfile::tempdir().unwrap();
        let zip = dir.path().join("missing.zip");

        let result = zip_folder(&dir.path().join("no-such-folder"), &zip);

        assert!(result.is_err());
        assert!(!zip.exists());
    }
}
