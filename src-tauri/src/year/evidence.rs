//! Evidence PDFs chosen in the file panel and not yet attached, by token; the page only ever holds the token.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use burrow_core::lock::MutexExt;

/// A chosen evidence PDF as the page shows it.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct EvidenceChoice {
    pub token: String,
    pub file_name: String,
}

#[derive(Default)]
pub struct EvidenceQueue(Mutex<HashMap<String, PathBuf>>);

impl EvidenceQueue {
    pub fn clear(&self) {
        self.0.lock_unpoisoned().clear();
    }

    pub fn put(&self, path: PathBuf) -> EvidenceChoice {
        let token = uuid::Uuid::new_v4().to_string();
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.0.lock_unpoisoned().insert(token.clone(), path);
        EvidenceChoice { token, file_name }
    }

    /// The chosen file's path; it stays until a profile switch, so a failed add can be tried again.
    pub fn path(&self, token: &str) -> AppResult<PathBuf> {
        self.0.lock_unpoisoned().get(token).cloned().ok_or_else(|| {
            AppError::NotFound(crate::tr!(
                "This PDF is no longer chosen; choose it again",
                "Dieses PDF ist nicht mehr gewählt; wähl es noch einmal"
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_chosen_file_is_named_and_found_again_by_its_token() {
        let queue = EvidenceQueue::default();

        let choice = queue.put(PathBuf::from("/demo/scans/receipt-books.pdf"));

        assert_eq!(choice.file_name, "receipt-books.pdf");
        assert_eq!(
            queue.path(&choice.token).unwrap(),
            PathBuf::from("/demo/scans/receipt-books.pdf")
        );
        assert_eq!(
            queue.path(&choice.token).unwrap(),
            PathBuf::from("/demo/scans/receipt-books.pdf")
        );
    }

    #[test]
    fn every_choice_gets_its_own_token() {
        let queue = EvidenceQueue::default();

        let first = queue.put(PathBuf::from("/demo/a.pdf"));
        let second = queue.put(PathBuf::from("/demo/b.pdf"));

        assert_ne!(first.token, second.token);
        assert_eq!(
            queue.path(&first.token).unwrap(),
            PathBuf::from("/demo/a.pdf")
        );
        assert_eq!(
            queue.path(&second.token).unwrap(),
            PathBuf::from("/demo/b.pdf")
        );
    }

    #[test]
    fn an_unknown_token_is_not_found() {
        let queue = EvidenceQueue::default();
        queue.put(PathBuf::from("/demo/a.pdf"));

        let err = queue.path("no-such-token").unwrap_err();

        assert_eq!(err.kind(), crate::error::ErrorKind::NotFound);
    }

    #[test]
    fn clearing_forgets_every_token() {
        let queue = EvidenceQueue::default();
        let choice = queue.put(PathBuf::from("/demo/a.pdf"));

        queue.clear();

        assert!(matches!(
            queue.path(&choice.token),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn a_choice_reaches_the_page_in_camel_case() {
        let choice = EvidenceChoice {
            token: "t-1".into(),
            file_name: "receipt.pdf".into(),
        };

        assert_eq!(
            serde_json::to_value(choice).unwrap(),
            json!({ "token": "t-1", "fileName": "receipt.pdf" })
        );
    }
}
