//! Files the owner picks or drops, read whole: a size cap and a regular-file check come first.

use std::io::Read;
use std::path::Path;

use crate::error::{AppError, AppResult};
use crate::tr;

/// A bank statement, an invoice or a payslip; scans of many pages stay well below.
pub const MAX_PDF_BYTES: u64 = 50 << 20;
/// A rules file.
pub const MAX_JSON_BYTES: u64 = 1 << 20;

/// The bytes of the regular file at `path`, refused when it has more than `max`.
pub fn read(path: &Path, max: u64) -> AppResult<Vec<u8>> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let file = std::fs::File::open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(AppError::InvalidInput(tr!(
            "{name} isn't a file",
            "{name} ist keine Datei"
        )));
    }
    let too_large = || {
        let mb = max >> 20;
        AppError::InvalidInput(tr!(
            "{name} is larger than {mb} MB",
            "{name} ist größer als {mb} MB"
        ))
    };
    if meta.len() > max {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(too_large());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_config_dir;

    const MAX: u64 = 16;

    #[test]
    fn a_file_of_exactly_the_maximum_size_is_read_whole() {
        let dir = temp_config_dir();
        let path = dir.path().join("statement.pdf");
        let content = vec![7u8; MAX as usize];
        std::fs::write(&path, &content).expect("write");
        assert_eq!(read(&path, MAX).expect("reads"), content);
    }

    #[test]
    fn a_smaller_file_is_read_whole() {
        let dir = temp_config_dir();
        let path = dir.path().join("rules.json");
        std::fs::write(&path, b"{}").expect("write");
        assert_eq!(read(&path, MAX).expect("reads"), b"{}".to_vec());
    }

    #[test]
    fn a_file_one_byte_over_the_maximum_is_refused() {
        let dir = temp_config_dir();
        let path = dir.path().join("invoice.pdf");
        std::fs::write(&path, vec![0u8; MAX as usize + 1]).expect("write");
        let err = read(&path, MAX).expect_err("too large");
        assert!(matches!(err, AppError::InvalidInput(_)), "{err:?}");
    }

    #[test]
    fn a_directory_is_refused() {
        let dir = temp_config_dir();
        let err = read(dir.path(), MAX).expect_err("not a file");
        assert!(matches!(err, AppError::InvalidInput(_)), "{err:?}");
    }

    #[test]
    fn a_missing_path_is_an_io_error() {
        let dir = temp_config_dir();
        let err = read(&dir.path().join("missing.pdf"), MAX).expect_err("missing");
        assert!(matches!(err, AppError::Io(_)), "{err:?}");
    }
}
