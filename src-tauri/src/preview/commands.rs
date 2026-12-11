//! The native preview as Tauri commands; the page's `PdfPreview` placeholder drives them.

use tauri::{AppHandle, Manager, State};

use super::{PdfSource, Prepared};
use crate::error::{AppError, AppResult};
use crate::platform::pdf_view::{self, Change, Covers, Frame};
use crate::state::AppState;
use crate::tr;
use crate::window::MAIN;

fn main_window(app: &AppHandle) -> AppResult<tauri::WebviewWindow> {
    app.get_webview_window(MAIN).ok_or_else(|| {
        AppError::Internal(tr!("The main window is gone", "Das Hauptfenster ist weg"))
    })
}

fn change(app: &AppHandle, change: Change) -> AppResult<()> {
    pdf_view::apply(&main_window(app)?, change)
}

/// Whether the preview is on screen; `scripts/dev/e2e.sh` checks it around sheets, menus and toasts.
#[cfg(debug_assertions)]
#[tauri::command]
pub async fn pdf_view_visible(app: AppHandle) -> AppResult<bool> {
    pdf_view::visible(&main_window(&app)?)
}

/// Finds and checks the PDF off the main thread; the token it returns lets `pdf_view_show` place it.
#[tauri::command]
pub async fn pdf_view_prepare(
    state: State<'_, AppState>,
    prepared: State<'_, Prepared>,
    source: PdfSource,
) -> AppResult<u32> {
    let db = state.db();
    let path = super::resolve(&db, db.dir(), &source)?;
    super::check_pdf(&path)?;
    Ok(prepared.put(path))
}

/// Plain, like moving and hiding, so the three apply in the order the page sends them.
#[tauri::command]
pub fn pdf_view_show(
    app: AppHandle,
    prepared: State<'_, Prepared>,
    token: u32,
    frame: Frame,
) -> AppResult<()> {
    let path = prepared.take(token).ok_or_else(|| {
        AppError::NotFound(tr!(
            "A newer preview replaced this one",
            "Eine neuere Vorschau hat diese ersetzt"
        ))
    })?;
    change(&app, Change::Show { path, frame })
}

#[tauri::command]
pub fn pdf_view_move(app: AppHandle, frame: Frame) -> AppResult<()> {
    change(&app, Change::Move(frame))
}

#[tauri::command]
pub fn pdf_view_hide(app: AppHandle) -> AppResult<()> {
    hide(&app)
}

pub fn hide(app: &AppHandle) -> AppResult<()> {
    change(app, Change::Hide)
}

/// Every PDF of `kind` in the order of the list it was opened from, filtered by that list's `query`; `year` is
/// the tax year a document was opened from, `by_month` whether that page listed its rows by month.
#[tauri::command]
pub async fn pdf_sequence(
    state: State<'_, AppState>,
    kind: super::SourceKind,
    year: Option<i32>,
    query: String,
    by_month: bool,
) -> AppResult<Vec<crate::search::Target>> {
    let origin = super::sequence::Origin {
        year,
        query: &query,
        by_month,
    };
    super::sequence::sequence(
        &state.db(),
        kind,
        origin,
        state.settings.get().number_format(),
        crate::date::DateOrder::system(),
    )
}

/// What the page draws above the preview: a sheet hides it, menus, toasts and tooltips cut holes (ADR 0057).
#[tauri::command]
pub fn pdf_view_cover(app: AppHandle, covers: Covers) -> AppResult<()> {
    change(&app, Change::Cover(covers))
}
