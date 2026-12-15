//! The app's error type and its JSON shape across the Tauri boundary (`{ kind, message, field? }`, ADR 0003).
//! Features add kinds as the UI needs to tell their failures apart.

use serde::{Deserialize, Serialize, Serializer};
use ts_rs::TS;

pub type AppResult<T> = Result<T, AppError>;

/// Every error that crosses the Tauri boundary.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum AppError {
    #[error("{}", file_error(.0))]
    Io(String),
    #[error("{0}")]
    InvalidInput(String),
    /// Invalid input in one form field; `field` is its path (`account.iban`).
    #[error("`{field}`: {message}")]
    InvalidField { field: String, message: String },
    #[error("{0}")]
    NotFound(String),
    /// A bug or a broken invariant, not a user mistake.
    #[error("{0}")]
    Internal(String),
}

/// In the UI language when the error is shown.
fn file_error(message: &str) -> String {
    crate::tr!("File error: {message}", "Dateifehler: {message}")
}

impl AppError {
    pub fn kind(&self) -> ErrorKind {
        match self {
            AppError::Io(_) => ErrorKind::Io,
            AppError::InvalidInput(_) | AppError::InvalidField { .. } => ErrorKind::InvalidInput,
            AppError::NotFound(_) => ErrorKind::NotFound,
            AppError::Internal(_) => ErrorKind::Internal,
        }
    }

    pub fn field(&self) -> Option<FieldJson<'_>> {
        match self {
            AppError::InvalidField { field, message } => Some(FieldJson {
                path: field,
                message,
            }),
            _ => None,
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ErrorJson {
            kind: self.kind(),
            message: self.to_string(),
            field: self.field(),
        }
        .serialize(serializer)
    }
}

/// The JSON shape of an `AppError`.
#[derive(Serialize, TS)]
#[ts(export, export_to = "src/api/types.gen.ts", rename = "AppError")]
struct ErrorJson<'a> {
    kind: ErrorKind,
    message: String,
    /// The form field the error is about (`InvalidField` only).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    field: Option<FieldJson<'a>>,
}

/// `message` is the error's message without the `` `path`: `` prefix.
#[derive(Serialize, TS, Debug, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts", rename = "AppErrorField")]
pub struct FieldJson<'a> {
    pub path: &'a str,
    pub message: &'a str,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    Io,
    InvalidInput,
    NotFound,
    Internal,
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Io(e.to_string())
    }
}

/// Burrow's own text is English only.
impl From<burrow_core::json_file::SaveError> for AppError {
    fn from(e: burrow_core::json_file::SaveError) -> Self {
        use burrow_core::json_file::SaveError;
        match e {
            SaveError::Unreadable(path) => AppError::Io(crate::tr!(
                "{} could not be read or moved aside, so it is not overwritten",
                "{} konnte weder gelesen noch beiseitegelegt werden und wird daher nicht überschrieben",
                path.display()
            )),
            SaveError::ReadOnly(path) => AppError::Io(crate::tr!(
                "{} is open read-only",
                "{} ist nur zum Lesen geöffnet",
                path.display()
            )),
            SaveError::Io(e) => e.into(),
        }
    }
}

/// Burrow's own text is English only.
impl From<burrow_core::bus::BusError> for AppError {
    fn from(e: burrow_core::bus::BusError) -> Self {
        use burrow_core::bus::BusError;
        match e {
            BusError::Unknown(id) => {
                AppError::NotFound(crate::tr!("No command {id}", "Kein Befehl {id}"))
            }
            BusError::Disabled(id) => AppError::InvalidInput(crate::tr!(
                "{id} isn't available right now",
                "{id} ist gerade nicht verfügbar"
            )),
        }
    }
}

/// Burrow's own text is English only.
impl From<burrow_core::keybindings::KeyError> for AppError {
    fn from(e: burrow_core::keybindings::KeyError) -> Self {
        use burrow_core::keybindings::KeyError;
        match e {
            KeyError::NoCommand => AppError::InvalidInput(crate::tr!(
                "A shortcut needs a command",
                "Ein Kurzbefehl braucht einen Befehl"
            )),
            KeyError::InvalidBinding(_) => not_a_key(),
            KeyError::Save(e) => e.into(),
        }
    }
}

/// Burrow's own text is English only.
impl From<burrow_tauri::menu::KeyRefusal> for AppError {
    fn from(e: burrow_tauri::menu::KeyRefusal) -> Self {
        use burrow_tauri::menu::KeyRefusal;
        match e {
            KeyRefusal::Unreadable => not_a_key(),
            KeyRefusal::TakesNoKey => AppError::InvalidInput(crate::tr!(
                "This menu item takes no shortcut",
                "Dieser Menüpunkt nimmt keinen Kurzbefehl"
            )),
            KeyRefusal::NotOnMenu(binding) => AppError::InvalidInput(crate::tr!(
                "{} can't go on a menu item: it needs ⌘ or ⌃ and a key the menu can show",
                "{} passt nicht in ein Menü: Es braucht ⌘ oder ⌃ und eine Taste, die das Menü zeigen kann",
                burrow_core::keys::binding_label(&binding)
            )),
            KeyRefusal::Reserved(native) => AppError::InvalidInput(crate::tr!(
                "macOS keeps this key for {}",
                "macOS behält diese Taste für {}",
                crate::menu::native_label(native)
            )),
        }
    }
}

fn not_a_key() -> AppError {
    AppError::InvalidInput(crate::tr!("This is not a key", "Das ist keine Taste"))
}

impl From<burrow_core::process::RunError> for AppError {
    fn from(e: burrow_core::process::RunError) -> Self {
        AppError::Io(e.to_string())
    }
}

/// A database error is a bug or a broken file, never the owner's input.
impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        AppError::Internal(crate::tr!("Database: {e}", "Datenbank: {e}"))
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::InvalidInput(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn serializes_kind_and_message() {
        assert_eq!(
            serde_json::to_value(AppError::NotFound("Statement 3".into())).unwrap(),
            json!({ "kind": "not_found", "message": "Statement 3" })
        );
    }

    #[test]
    fn invalid_field_serializes_its_path_and_message_without_prefix() {
        let err = AppError::InvalidField {
            field: "account.iban".into(),
            message: "must not be empty".into(),
        };
        assert_eq!(
            serde_json::to_value(&err).unwrap(),
            json!({
                "kind": "invalid_input",
                "message": "`account.iban`: must not be empty",
                "field": { "path": "account.iban", "message": "must not be empty" }
            })
        );
    }

    #[test]
    fn field_is_present_only_for_invalid_field() {
        let err = AppError::InvalidField {
            field: "a".into(),
            message: "b".into(),
        };
        assert_eq!(
            err.field(),
            Some(FieldJson {
                path: "a",
                message: "b"
            })
        );
        assert_eq!(AppError::InvalidInput("x".into()).field(), None);
        assert_eq!(
            serde_json::to_value(AppError::Internal("broken".into())).unwrap(),
            json!({ "kind": "internal", "message": "broken" })
        );
    }

    #[test]
    fn every_variant_has_its_kind() {
        let cases = [
            (AppError::Io(String::new()), ErrorKind::Io),
            (
                AppError::InvalidInput(String::new()),
                ErrorKind::InvalidInput,
            ),
            (
                AppError::InvalidField {
                    field: "a".into(),
                    message: "b".into(),
                },
                ErrorKind::InvalidInput,
            ),
            (AppError::NotFound(String::new()), ErrorKind::NotFound),
            (AppError::Internal(String::new()), ErrorKind::Internal),
        ];
        for (err, kind) in cases {
            assert_eq!(err.kind(), kind, "{err:?}");
        }
    }

    #[test]
    fn kinds_serialize_in_snake_case() {
        for (kind, wire) in [
            (ErrorKind::Io, "io"),
            (ErrorKind::InvalidInput, "invalid_input"),
            (ErrorKind::NotFound, "not_found"),
            (ErrorKind::Internal, "internal"),
        ] {
            assert_eq!(serde_json::to_value(kind).unwrap(), json!(wire), "{wire}");
        }
    }

    #[test]
    fn io_errors_convert_to_io_with_a_file_error_message() {
        let err = AppError::from(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "denied",
        ));
        assert_eq!(err, AppError::Io("denied".into()));
        assert_eq!(err.to_string(), "File error: denied");
    }

    #[test]
    fn io_errors_and_database_errors_read_in_the_current_language() {
        use crate::i18n::with_lang;
        use crate::settings::Language;
        let io = AppError::Io("denied".into());
        let database = AppError::from(rusqlite::Error::QueryReturnedNoRows);

        for (language, file, prefix) in [
            (Language::En, "File error: denied", "Database: "),
            (Language::De, "Dateifehler: denied", "Datenbank: "),
        ] {
            with_lang(language, || {
                assert_eq!(io.to_string(), file, "{language:?}");
                let AppError::Internal(message) =
                    AppError::from(rusqlite::Error::QueryReturnedNoRows)
                else {
                    panic!("not internal");
                };
                assert!(message.starts_with(prefix), "{language:?}: {message}");
            });
        }
        assert_eq!(database.kind(), ErrorKind::Internal);
    }

    #[test]
    fn save_errors_read_in_the_current_language() {
        use crate::i18n::with_lang;
        use crate::settings::Language;
        use burrow_core::json_file::SaveError;
        use std::path::PathBuf;

        let path = || PathBuf::from("/demo/reminders.json");
        for (language, unreadable, read_only) in [
            (
                Language::En,
                "File error: /demo/reminders.json could not be read or moved aside, so it is not overwritten",
                "File error: /demo/reminders.json is open read-only",
            ),
            (
                Language::De,
                "Dateifehler: /demo/reminders.json konnte weder gelesen noch beiseitegelegt werden und wird daher nicht überschrieben",
                "Dateifehler: /demo/reminders.json ist nur zum Lesen geöffnet",
            ),
        ] {
            with_lang(language, || {
                let err = AppError::from(SaveError::Unreadable(path()));
                assert_eq!(err.kind(), ErrorKind::Io, "{language:?}");
                assert_eq!(err.to_string(), unreadable, "{language:?}");

                let err = AppError::from(SaveError::ReadOnly(path()));
                assert_eq!(err.kind(), ErrorKind::Io, "{language:?}");
                assert_eq!(err.to_string(), read_only, "{language:?}");
            });
        }
    }

    #[test]
    fn a_save_io_error_converts_to_io() {
        use burrow_core::json_file::SaveError;
        let err = AppError::from(SaveError::Io(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "denied",
        )));
        assert_eq!(err, AppError::Io("denied".into()));
    }

    fn in_both_languages(make: impl Fn() -> AppError) -> [(ErrorKind, String); 2] {
        use crate::i18n::with_lang;
        use crate::settings::Language;
        [Language::En, Language::De].map(|language| {
            with_lang(language, || {
                let err = make();
                (err.kind(), err.to_string())
            })
        })
    }

    #[test]
    fn bus_errors_map_to_a_kind_and_read_in_both_languages() {
        use burrow_core::bus::BusError;
        assert_eq!(
            in_both_languages(|| BusError::Unknown("go:nowhere".into()).into()),
            [
                (ErrorKind::NotFound, "No command go:nowhere".to_string()),
                (ErrorKind::NotFound, "Kein Befehl go:nowhere".to_string()),
            ]
        );
        assert_eq!(
            in_both_languages(|| BusError::Disabled("year:close".into()).into()),
            [
                (
                    ErrorKind::InvalidInput,
                    "year:close isn't available right now".to_string()
                ),
                (
                    ErrorKind::InvalidInput,
                    "year:close ist gerade nicht verfügbar".to_string()
                ),
            ]
        );
    }

    #[test]
    fn key_errors_map_to_a_kind_and_read_in_both_languages() {
        use burrow_core::json_file::SaveError;
        use burrow_core::keybindings::KeyError;
        assert_eq!(
            in_both_languages(|| KeyError::NoCommand.into()),
            [
                (
                    ErrorKind::InvalidInput,
                    "A shortcut needs a command".to_string()
                ),
                (
                    ErrorKind::InvalidInput,
                    "Ein Kurzbefehl braucht einen Befehl".to_string()
                ),
            ]
        );
        assert_eq!(
            in_both_languages(|| KeyError::InvalidBinding("Hyper+K".into()).into()),
            [
                (ErrorKind::InvalidInput, "This is not a key".to_string()),
                (ErrorKind::InvalidInput, "Das ist keine Taste".to_string()),
            ]
        );
        let saved = AppError::from(KeyError::Save(SaveError::Io(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "denied",
        ))));
        assert_eq!(saved, AppError::Io("denied".into()));
    }

    #[test]
    fn key_refusals_map_to_a_kind_and_read_in_both_languages() {
        use burrow_tauri::menu::KeyRefusal;
        assert_eq!(
            in_both_languages(|| KeyRefusal::Unreadable.into()),
            [
                (ErrorKind::InvalidInput, "This is not a key".to_string()),
                (ErrorKind::InvalidInput, "Das ist keine Taste".to_string()),
            ]
        );
        assert_eq!(
            in_both_languages(|| KeyRefusal::TakesNoKey.into()),
            [
                (
                    ErrorKind::InvalidInput,
                    "This menu item takes no shortcut".to_string()
                ),
                (
                    ErrorKind::InvalidInput,
                    "Dieser Menüpunkt nimmt keinen Kurzbefehl".to_string()
                ),
            ]
        );
        assert_eq!(
            in_both_languages(|| KeyRefusal::NotOnMenu("Mod+Shift+K".into()).into()),
            [
                (
                    ErrorKind::InvalidInput,
                    "⇧⌘K can't go on a menu item: it needs ⌘ or ⌃ and a key the menu can show"
                        .to_string()
                ),
                (
                    ErrorKind::InvalidInput,
                    "⇧⌘K passt nicht in ein Menü: Es braucht ⌘ oder ⌃ und eine Taste, die das Menü zeigen kann"
                        .to_string()
                ),
            ]
        );
        let name = crate::APP_NAME;
        assert_eq!(
            in_both_languages(|| KeyRefusal::Reserved(burrow_tauri::menu::Native::Hide).into()),
            [
                (
                    ErrorKind::InvalidInput,
                    format!("macOS keeps this key for Hide {name}")
                ),
                (
                    ErrorKind::InvalidInput,
                    format!("macOS behält diese Taste für {name} ausblenden")
                ),
            ]
        );
    }

    #[test]
    fn json_errors_convert_to_invalid_input() {
        let parse_error = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        let message = parse_error.to_string();
        let err = AppError::from(parse_error);
        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert_eq!(err.to_string(), message);
    }
}
