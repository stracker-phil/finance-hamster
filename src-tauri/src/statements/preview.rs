//! What the Import sheet shows for one statement: what was read, the balance and how it continues the account.

use serde::Serialize;
use ts_rs::TS;

use super::check::{self, Chain, Previous};
use super::import::{Pending, number_label};
use super::parse::model::ParsedStatement;
use super::store;
use crate::date::{self, DateOrder};
use crate::db::Db;
use crate::error::AppResult;
use crate::money::{Money, format_money, format_plain, format_signed};
use crate::settings::NumberFormat;
use crate::tr;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum ChainKind {
    First,
    Continues,
    Gap,
}

/// What the Import sheet shows.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct ImportPreview {
    pub token: String,
    pub file_name: String,
    /// `Kontoauszug Nr. 010/2026 · 4 pages · 1 Nov – 10 Nov 2026`; a batch counts its statements.
    pub summary: String,
    /// The account's name; a batch for several accounts names them all.
    pub account_name: String,
    /// The statements Import stores: 1 for a single statement.
    pub statements: u32,
    /// A batch's statements that are already imported and left out, in words.
    pub skipped: Option<String>,
    pub lines: u32,
    /// `1,412.30 + 2,250.00 − 1,986.44 = 1,675.86`; for a batch, each account's first old balance → last new balance.
    pub balance: String,
    pub chain: ChainKind,
    pub chain_title: String,
    pub chain_detail: String,
    /// Where the PDF is copied, relative to the data folder; a batch's first statement.
    pub file: String,
}

/// The previous statement of the account, the one this one should continue.
pub(super) fn previous(
    db: &Db,
    account_id: &str,
    parsed: &ParsedStatement,
) -> AppResult<Option<Previous>> {
    let all = db.read(|c| store::statements_of(c, account_id))?;
    Ok(all
        .into_iter()
        .filter(|s| (s.year, s.number) < (parsed.year, parsed.number))
        .max_by_key(|s| (s.year, s.number))
        .map(|s| Previous {
            number: s.number,
            year: s.year,
            new_balance: s.new_balance,
        }))
}

pub fn preview(
    db: &Db,
    token: String,
    file_name: String,
    pending: &Pending,
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<ImportPreview> {
    let p = &pending.parsed;
    let balance = format!(
        "{} + {} − {} = {}",
        format_plain(p.old_balance, format),
        format_plain(p.credits, format),
        format_plain(p.debits.abs(), format),
        format_plain(p.new_balance, format)
    );
    let previous = previous(db, &pending.account.id, p)?;
    let (chain, chain_title, chain_detail) = match check::chain(previous.as_ref(), p) {
        Chain::First => (
            ChainKind::First,
            tr!(
                "The account's first statement",
                "Der erste Kontoauszug des Kontos"
            ),
            tr!(
                "Later statements are checked against it.",
                "Spätere Kontoauszüge werden daran geprüft."
            ),
        ),
        Chain::Continues => {
            let prev = previous
                .as_ref()
                .map(|q| number_label(q.number, q.year))
                .unwrap_or_default();
            (
                ChainKind::Continues,
                tr!(
                    "Continues {prev} without a gap",
                    "Schließt lückenlos an {prev} an"
                ),
                tr!(
                    "Old balance {} equals the last new balance.",
                    "Der alte Saldo {} entspricht dem letzten neuen Saldo.",
                    format_money(&Money::eur(p.old_balance), format)
                ),
            )
        }
        Chain::MissingNumbers { expected } => (
            ChainKind::Gap,
            tr!(
                "Statements are missing before this one",
                "Vor diesem fehlen Kontoauszüge"
            ),
            tr!(
                "Expected {} next; it imports, and the account shows the gap.",
                "Erwartet war {}; er wird importiert, und das Konto zeigt die Lücke.",
                number_label(expected, p.year)
            ),
        ),
        Chain::BalanceGap { previous } => (
            ChainKind::Gap,
            tr!(
                "The old balance doesn't continue the last statement",
                "Der alte Saldo schließt nicht an den letzten Kontoauszug an"
            ),
            tr!(
                "The last new balance was {}; it imports, and the account shows the gap.",
                "Der letzte neue Saldo war {}; er wird importiert, und das Konto zeigt die Lücke.",
                format_signed(&Money::eur(previous), format)
            ),
        ),
    };
    Ok(ImportPreview {
        token,
        file_name,
        summary: format!(
            "Kontoauszug {} · {} {} · {} – {}",
            number_label(p.number, p.year),
            pending.pages,
            if pending.pages == 1 {
                tr!("page", "Seite")
            } else {
                tr!("pages", "Seiten")
            },
            date::day_month(p.from, order),
            date::day_month_year(p.to, order)
        ),
        account_name: pending.account.name.clone(),
        statements: 1,
        skipped: None,
        lines: p.lines.len() as u32,
        balance,
        chain,
        chain_title,
        chain_detail,
        file: pending.file.clone(),
    })
}
