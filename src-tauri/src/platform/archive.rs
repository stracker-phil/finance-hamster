//! Zip archives through macOS's `ditto`, which keeps file dates and permissions.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use crate::error::{AppError, AppResult};

/// Packs `folder`, under its own name, into a new zip file at `zip` that only the owner can read; a failed run
/// leaves no file behind.
pub fn zip_folder(folder: &Path, zip: &Path) -> AppResult<()> {
    let status = Command::new("/usr/bin/ditto")
        .args(["-c", "-k", "--sequesterRsrc", "--keepParent"])
        .arg(folder)
        .arg(zip)
        .status()?;
    if status.success() {
        std::fs::set_permissions(zip, std::fs::Permissions::from_mode(0o600))?;
        return Ok(());
    }
    let _ = std::fs::remove_file(zip);
    Err(AppError::Io(format!(
        "ditto couldn't archive {} ({status})",
        folder.display()
    )))
}
