//! A document's bank lines in the year as payments, so the Months view shows each in the month the money left.

use super::facts::{day_text, eur};
use crate::date::DateOrder;
use crate::documents::amounts::{anv_cents, work_share_text};
use crate::documents::store::DocumentRow;
use crate::settings::NumberFormat;
use crate::statements::store::TransactionRow;

/// One bank line of a document, for the Months view: when the money left and what of it counts.
#[derive(Clone)]
pub struct Payment {
    pub date: String,
    /// What counts of it.
    pub cents: i64,
    /// What left the account.
    pub paid: i64,
    /// `2 Feb · €384.00 · 60 % for work`.
    pub detail: String,
}

/// Each line's counted share, the last one taking the rounding, so the payments add up to the document's
/// `counted`.
pub(super) fn of(
    doc: &DocumentRow,
    lines: &[&TransactionRow],
    counted: i64,
    format: NumberFormat,
    order: DateOrder,
) -> Vec<Payment> {
    let mut lines = lines.to_vec();
    lines.sort_by(|a, b| a.value_date.cmp(&b.value_date));
    let mut left = counted;
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let paid = line.outflow_cents();
            let cents = if i + 1 == lines.len() {
                left
            } else {
                anv_cents(paid, doc.work_share)
            };
            left -= cents;
            let day = day_text(&line.value_date, order);
            let detail = if doc.work_share == 100 {
                day
            } else {
                format!(
                    "{day} · {} · {}",
                    eur(paid, format),
                    work_share_text(doc.work_share)
                )
            };
            Payment {
                date: line.value_date.clone(),
                cents,
                paid,
                detail,
            }
        })
        .collect()
}
