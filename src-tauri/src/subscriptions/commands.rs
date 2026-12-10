use tauri::{AppHandle, State};

use super::Book;
use super::detail::{self, SubscriptionDetail};
use super::edit::{self, PlanForm, SubscriptionForm};
use super::notes;
use super::sheet::{self, MatchCount};
use super::view::{self, Format, SubscriptionsView};
use crate::date::DateOrder;
use crate::db::commands::announce;
use crate::db::{Source, Written};
use crate::error::AppResult;
use crate::state::AppState;

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn format(state: &AppState) -> Format {
    Format {
        number: state.settings.get().number_format(),
        order: DateOrder::system(),
    }
}

fn done(app: &AppHandle, written: Written) -> String {
    announce(app, &written);
    written.label
}

/// `query` keeps the subscriptions whose name or category contains it.
#[tauri::command]
pub async fn subscriptions_view(
    state: State<'_, AppState>,
    query: String,
    category: Option<String>,
) -> AppResult<SubscriptionsView> {
    let book = state.db().read(Book::load)?;
    let items = crate::rules::items(&state.db())?;
    Ok(view::subscriptions(
        &book,
        items,
        &query,
        category.as_deref(),
        today(),
        &format(&state),
    ))
}

#[tauri::command]
pub async fn subscription_detail(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<SubscriptionDetail> {
    let book = state.db().read(Book::load)?;
    let accounts = state.db().read(crate::accounts::rows)?;
    let items = crate::rules::items(&state.db())?;
    detail::detail(&book, &id, &accounts, &items, today(), &format(&state))
}

/// Adds a subscription (`id` null) or fixes one; returns the label of the change.
#[tauri::command]
pub async fn subscription_save(
    app: AppHandle,
    state: State<'_, AppState>,
    id: Option<String>,
    form: SubscriptionForm,
) -> AppResult<String> {
    let written = match id {
        Some(id) => edit::update(&state.db(), &id, &form, today(), now(), Source::Ui)?,
        None => edit::create(&state.db(), &form, today(), now(), Source::Ui)?,
    };
    Ok(done(&app, written))
}

#[tauri::command]
pub async fn subscription_change_plan(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    form: PlanForm,
) -> AppResult<String> {
    let written = edit::change_plan(&state.db(), &id, &form, now(), Source::Ui)?;
    Ok(done(&app, written))
}

/// Ends a subscription today, or resumes it.
#[tauri::command]
pub async fn subscription_set_ended(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    ended: bool,
) -> AppResult<String> {
    let ended_on = ended.then(|| crate::date::iso(today()));
    let written = edit::set_ended(&state.db(), &id, ended_on.as_deref(), now(), Source::Ui)?;
    Ok(done(&app, written))
}

#[tauri::command]
pub async fn subscription_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> AppResult<String> {
    let written = edit::delete(&state.db(), &id, now(), Source::Ui)?;
    Ok(done(&app, written))
}

/// How many statement lines the sheet's bank text and amount match, with the tile letter and start label.
#[tauri::command]
pub async fn subscription_match_count(
    state: State<'_, AppState>,
    form: SubscriptionForm,
) -> AppResult<MatchCount> {
    let lines = state
        .db()
        .read(crate::statements::store::all_transactions)?;
    Ok(sheet::match_count(&lines, &form, today(), &format(&state)))
}

/// What the New sheet starts from: empty, or prefilled from bank line `line_id` with `term` (text of the line)
/// as its match text.
#[tauri::command]
pub async fn subscription_new_form(
    state: State<'_, AppState>,
    line_id: Option<String>,
    term: Option<String>,
) -> AppResult<SubscriptionForm> {
    let reminder = state.settings.get().default_reminder;
    let Some(line_id) = line_id else {
        return Ok(sheet::blank(crate::date::iso(today()), reminder));
    };
    let format = format(&state);
    state
        .db()
        .read(|c| sheet::prefill(c, &line_id, term.as_deref(), reminder, &format))
}

/// What Change Plan starts from; `line_id` is the bank line it was opened from.
#[tauri::command]
pub async fn subscription_plan_form(
    state: State<'_, AppState>,
    id: String,
    line_id: Option<String>,
) -> AppResult<PlanForm> {
    let book = state.db().read(Book::load)?;
    let line = match line_id {
        Some(line_id) => state
            .db()
            .read(|c| crate::statements::store::transaction_by_id(c, &line_id))?,
        None => None,
    };
    detail::plan_form(&book, &id, line.as_ref(), today(), &format(&state))
}

/// The day the current plan ends when the next starts on `start`, as the Change Plan sheet says it; null
/// while `start` isn't a date.
#[tauri::command]
pub async fn subscription_plan_ends(
    state: State<'_, AppState>,
    start: String,
) -> AppResult<Option<String>> {
    Ok(sheet::plan_ends(&start, &format(&state)))
}

/// Opens `url`, one of the links in the subscription's notes, in the browser; Hamster itself loads nothing.
#[tauri::command]
pub async fn subscription_open_link(
    state: State<'_, AppState>,
    id: String,
    url: String,
) -> AppResult<()> {
    let book = state.db().read(Book::load)?;
    crate::platform::browser::open(notes::link_of(&book, &id, &url)?)
}
