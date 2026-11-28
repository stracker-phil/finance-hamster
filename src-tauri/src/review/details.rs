//! One bank line as the Review card shows it, for sheets that decide it again: its account, day, amount and the
//! booking text as printed, to select and copy from.

use serde::Serialize;
use ts_rs::TS;

use super::{account_tile, raw_text, title_of};
use crate::accounts;
use crate::date::{self, DateOrder};
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::money::{Money, format_money, format_signed};
use crate::settings::NumberFormat;
use crate::statements::store as statements;

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct LineDetails {
    pub account_name: String,
    pub account_letter: String,
    pub account_tone: i64,
    /// `Tue, 10 Nov 2026`.
    pub date: String,
    pub title: String,
    pub amount: String,
    /// The foreign amount of a card payment, `USD 24.00`.
    pub original: Option<String>,
    /// The booking text and its detail lines as printed.
    pub raw: String,
}

pub fn line_details(
    db: &Db,
    line_id: &str,
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<LineDetails> {
    let t = db
        .read(|c| statements::transaction_by_id(c, line_id))?
        .ok_or_else(|| {
            AppError::NotFound(crate::tr!(
                "This bank line no longer exists",
                "Diese Buchung gibt es nicht mehr"
            ))
        })?;
    let accounts = db.read(accounts::rows)?;
    let (account_tone, account_name) = account_tile(&accounts, &t.account_id);
    let original = match (t.original_cents, &t.original_currency) {
        (Some(cents), Some(currency)) => Some(format_money(
            &Money {
                cents,
                currency: currency.clone(),
            },
            format,
        )),
        _ => None,
    };
    Ok(LineDetails {
        account_letter: crate::tile::letter(&account_name),
        account_name,
        account_tone,
        date: date::parse(&t.value_date)
            .map(|d| date::weekday_short_year(d, order))
            .unwrap_or_default(),
        title: title_of(&t),
        amount: format_signed(&Money::eur(t.cents), format),
        original,
        raw: raw_text(&t),
    })
}
