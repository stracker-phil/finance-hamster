use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use ts_rs::TS;

use super::status::{self, StatusGroup};
use super::{FileCheck, LastCheck};
use crate::error::AppResult;
use crate::events::FILES_CHECKED;
use crate::state::AppState;

/// Checks every stored PDF now; the banner and Settings follow the event.
#[tauri::command]
pub async fn files_verify(
    app: AppHandle,
    state: State<'_, AppState>,
    last: State<'_, LastCheck>,
) -> AppResult<FileCheck> {
    let db = state.db();
    let check = super::verify(&db, db.dir(), chrono::Utc::now().timestamp_millis())?;
    // A switch during the check must not show the old profile's problems.
    if state.db().dir() == db.dir() {
        last.set(check.clone());
        let _ = app.emit(FILES_CHECKED, ());
    }
    Ok(check)
}

/// The last check with the day it ran (`13 Nov`), as Settings → Privacy says it.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct LastFileCheck {
    #[serde(flatten)]
    pub check: FileCheck,
    pub day: String,
}

/// The last check since launch; None before the first.
#[tauri::command]
pub fn files_last_check(last: State<'_, LastCheck>) -> Option<LastFileCheck> {
    last.get().map(|check| LastFileCheck {
        day: status::local_day(check.at, crate::date::system_order()),
        check,
    })
}

#[tauri::command]
pub async fn status_view(
    state: State<'_, AppState>,
    last: State<'_, LastCheck>,
) -> AppResult<Vec<StatusGroup>> {
    let db = state.db();
    status::status(
        &db,
        db.dir(),
        last.get().as_ref(),
        chrono::Local::now().date_naive(),
        crate::date::system_order(),
    )
}

/// Opens Settings at a page or row, e.g. `verify-files` from the main window's banner.
#[tauri::command]
pub fn settings_show(app: AppHandle, page: String) {
    crate::window::settings::open(&app, Some(&page));
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use serde_json::json;

    use super::*;
    use crate::date::DateOrder;
    use crate::integrity::{FileProblem, FileTrouble};

    #[test]
    fn the_last_check_travels_flat_with_the_day_it_ran() {
        let last = LastFileCheck {
            check: FileCheck {
                checked: 3,
                problems: vec![FileProblem {
                    trouble: FileTrouble::Missing,
                    file: "docs/2026/2026-11-10-invoice-a.pdf".into(),
                    what: "Document · Invoice A".into(),
                }],
                at: 1_700_000_000_000,
            },
            day: "13 Nov".into(),
        };

        assert_eq!(
            serde_json::to_value(&last).unwrap(),
            json!({
                "checked": 3,
                "problems": [{
                    "trouble": "missing",
                    "file": "docs/2026/2026-11-10-invoice-a.pdf",
                    "what": "Document · Invoice A"
                }],
                "at": 1_700_000_000_000_i64,
                "day": "13 Nov"
            })
        );
    }

    #[test]
    fn the_day_of_a_check_is_its_local_day_in_the_date_order() {
        let at = chrono::Local
            .with_ymd_and_hms(2026, 11, 13, 12, 0, 0)
            .unwrap()
            .timestamp_millis();

        assert_eq!(status::local_day(at, DateOrder::DayFirst), "13 Nov");
        assert_eq!(status::local_day(at, DateOrder::MonthFirst), "Nov 13");
    }
}
