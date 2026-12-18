//! What the report shows of a document paid through bank lines: each line as a payment under its row, and in
//! its Details the invoice's amount in another currency and the work share, since the payments carry the amounts.

use std::collections::HashMap;

use super::super::payments::Payment;
use super::layout;
use super::model::{ReportPayment, grouped};
use crate::db::Db;
use crate::documents::amounts::work_share_text;
use crate::documents::store::{self as documents, DocumentRow};
use crate::error::AppResult;

#[derive(Clone, Debug, PartialEq)]
pub struct Paid {
    /// `Rechnung 105,60 USD · 60 % beruflich`; empty for an invoice in EUR paid in full for work.
    pub detail: String,
    pub payments: Vec<ReportPayment>,
    /// The document's own date (`YYYY-MM-DD`); its first payment may come later.
    pub date: Option<String>,
}

/// By document id.
pub(super) fn of(
    db: &Db,
    payments: &HashMap<String, Vec<Payment>>,
) -> AppResult<HashMap<String, Paid>> {
    let mut all = HashMap::new();
    for (id, lines) in payments {
        if let Some(doc) = db.read(|c| documents::document_by_id(c, id))? {
            all.insert(id.clone(), paid(&doc, lines));
        }
    }
    Ok(all)
}

fn paid(doc: &DocumentRow, lines: &[Payment]) -> Paid {
    let invoice = match (doc.invoice_currency.as_deref(), doc.invoice_cents) {
        (Some(currency), Some(cents)) if currency != "EUR" => {
            Some(format!("Rechnung {} {currency}", grouped(cents)))
        }
        _ => None,
    };
    let share = (doc.work_share != 100).then(|| work_share_text(doc.work_share));
    let detail = [invoice, share]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    let payments = lines
        .iter()
        .map(|p| ReportPayment {
            date: crate::date::parse(&p.date).map_or_else(|| p.date.clone(), layout::day_in_year),
            label: if p.paid < 0 {
                "Rückzahlung"
            } else {
                "Zahlung"
            },
            amount: grouped(p.paid.abs()),
        })
        .collect();
    Paid {
        detail,
        payments,
        date: doc.pay_date.clone(),
    }
}
