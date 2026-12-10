//! Opening a web address in the default browser; Hamster itself loads nothing.

use crate::error::AppResult;

pub fn open(url: &str) -> AppResult<()> {
    std::process::Command::new("/usr/bin/open")
        .arg(url)
        .status()?;
    Ok(())
}
