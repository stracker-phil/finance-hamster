//! A document's bank lines in the year as one line of the report (`ReportRow::payments`):
//! `Rechnung 120,00 USD · Zahlung (EUR): 05.03. 111,42`.

use std::collections::HashMap;

use super::super::payments::Payment;
use super::model::grouped;
use crate::db::Db;
use crate::documents::store::{self as documents, DocumentRow};
use crate::error::AppResult;

/// By document id, for the documents that need one.
pub(super) fn lines(
    db: &Db,
    payments: &HashMap<String, Vec<Payment>>,
) -> AppResult<HashMap<String, String>> {
    let mut texts = HashMap::new();
    for (id, paid) in payments {
        if let Some(doc) = db.read(|c| documents::document_by_id(c, id))?
            && let Some(text) = text_of(&doc, paid)
        {
            texts.insert(id.clone(), text);
        }
    }
    Ok(texts)
}

/// Lists the payments when there are several, or when the invoice is in another currency.
fn text_of(doc: &DocumentRow, payments: &[Payment]) -> Option<String> {
    let foreign = doc.invoice_currency.as_deref().filter(|c| *c != "EUR");
    if payments.len() < 2 && foreign.is_none() {
        return None;
    }
    let invoice = match (foreign, doc.invoice_cents) {
        (Some(currency), Some(cents)) => format!("Rechnung {} {currency} · ", grouped(cents)),
        _ => String::new(),
    };
    let label = if payments.len() == 1 {
        "Zahlung"
    } else {
        "Zahlungen"
    };
    let list: Vec<String> = payments
        .iter()
        .map(|p| {
            let day = crate::date::parse(&p.date)
                .map_or_else(String::new, |d| d.format("%d.%m.").to_string());
            format!("{day} {}", grouped(p.paid))
        })
        .collect();
    Some(format!("{invoice}{label} (EUR): {}", list.join(" · ")))
}
