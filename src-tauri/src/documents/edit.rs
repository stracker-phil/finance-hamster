//! Changing one fact of a draft document, as one undoable op. The file moves afterwards (`files::relocate`).

use serde::Deserialize;
use ts_rs::TS;

use super::store::{self, DocumentRow, LinkRow, VendorRow};
use super::view::{editable, linked_lines, rules_year};
use super::{amounts, title_of};
use crate::date;
use crate::db::{Change, Db, Op, Source, Written};
use crate::error::{AppError, AppResult};
use crate::money::parse_cents;
use crate::rules;
use crate::statements::store as statements;
use crate::tr;

/// One field of the Document page.
#[derive(Deserialize, Clone, Debug, PartialEq, TS)]
#[serde(tag = "field", rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum DocumentEdit {
    PayDate {
        value: Option<String>,
    },
    /// Typed while no bank line is linked.
    Paid {
        value: Option<String>,
    },
    /// A new name creates the vendor.
    Vendor {
        name: String,
    },
    Item {
        key: Option<String>,
    },
    /// Percent.
    /// As typed: `60`, `60 %`.
    WorkShare {
        value: String,
    },
    Note {
        text: String,
    },
    Invoice {
        amount: Option<String>,
        currency: String,
    },
    /// Years to depreciate over; none returns to the item's asset class.
    UsefulLife {
        years: Option<u32>,
    },
    Link {
        line: String,
    },
    Unlink {
        line: String,
    },
}

fn invalid(field: &str, message: String) -> AppError {
    AppError::InvalidField {
        field: format!("document.{field}"),
        message,
    }
}

fn typed(text: &Option<String>) -> Option<&str> {
    text.as_deref().map(str::trim).filter(|t| !t.is_empty())
}

/// The amount typed into `field`, without sign; None when nothing was typed.
fn amount_cents(value: &Option<String>, field: &str) -> AppResult<Option<i64>> {
    typed(value)
        .map(|t| {
            parse_cents(t)
                .map(i64::abs)
                .ok_or_else(|| invalid(field, tr!("This isn't an amount", "Das ist kein Betrag")))
        })
        .transpose()
}

/// The field's name in the change's label: `Change Payment Date of …`.
fn field_name(change: &DocumentEdit) -> String {
    match change {
        DocumentEdit::PayDate { .. } => tr!("Payment Date", "Zahlungsdatum"),
        DocumentEdit::Paid { .. } => tr!("Amount Paid", "Bezahlten Betrag"),
        DocumentEdit::Vendor { .. } => tr!("Vendor", "Händler"),
        DocumentEdit::Item { .. } => tr!("Item", "Posten"),
        DocumentEdit::WorkShare { .. } => tr!("Work Share", "Beruflichen Anteil"),
        DocumentEdit::Note { .. } => tr!("Note", "Notiz"),
        DocumentEdit::Invoice { .. } => tr!("Invoice Amount", "Rechnungsbetrag"),
        DocumentEdit::UsefulLife { .. } => tr!("Useful Life", "Nutzungsdauer"),
        DocumentEdit::Link { .. } | DocumentEdit::Unlink { .. } => tr!("Bank Line", "Buchung"),
    }
}

fn label(change: &DocumentEdit, title: &str) -> String {
    match change {
        DocumentEdit::Link { .. } => tr!(
            "Link Bank Line to {title}",
            "Buchung mit {title} verknüpfen"
        ),
        DocumentEdit::Unlink { .. } => {
            tr!("Unlink Bank Line from {title}", "Buchung von {title} lösen")
        }
        _ => {
            let field = field_name(change);
            tr!("Change {field} of {title}", "{field} von {title} ändern")
        }
    }
}

/// Changes one field; None when the value is the one already stored.
pub fn edit(
    db: &Db,
    id: &str,
    change: &DocumentEdit,
    now: i64,
    source: Source,
) -> AppResult<Option<Written>> {
    let doc = db
        .read(|c| store::document_by_id(c, id))?
        .ok_or_else(|| AppError::NotFound(tr!("No document {id}", "Kein Beleg {id}")))?;
    editable(&doc)?;
    let vendors = db.read(store::vendors)?;
    let title = title_of(&doc, &vendors);
    let mut after = doc.clone();
    let mut changes = Vec::new();
    match change {
        DocumentEdit::PayDate { value } => {
            after.pay_date = typed(value)
                .map(|text| {
                    date::parse(text).map(date::iso).ok_or_else(|| {
                        invalid("payDate", tr!("This isn't a date", "Das ist kein Datum"))
                    })
                })
                .transpose()?;
        }
        DocumentEdit::Paid { value } => {
            if !linked_lines(db, id)?.is_empty() {
                return Err(invalid(
                    "paid",
                    tr!(
                        "The linked bank line is the amount paid",
                        "Die verknüpfte Buchung ist der bezahlte Betrag"
                    ),
                ));
            }
            after.paid_cents = amount_cents(value, "paid")?;
        }
        DocumentEdit::Vendor { name } => {
            let name = name.trim();
            if name.is_empty() {
                return Err(invalid(
                    "vendor",
                    tr!("Name the vendor", "Gib den Händler an"),
                ));
            }
            let vendor_id = match vendors.iter().find(|v| v.name.eq_ignore_ascii_case(name)) {
                Some(v) => v.id.clone(),
                None => {
                    let vendor = VendorRow {
                        id: uuid::Uuid::new_v4().to_string(),
                        name: name.to_string(),
                        default_item_key: None,
                        created_at: now,
                    };
                    changes.push(Change::insert(store::VENDORS, &vendor)?);
                    vendor.id
                }
            };
            after.vendor_id = Some(vendor_id);
        }
        DocumentEdit::Item { key } => match key.as_deref().filter(|k| !k.is_empty()) {
            None => after.item_key = None,
            Some(key) => {
                let ruleset = rules::ruleset_for_year(db, rules_year(&doc))?;
                if !ruleset
                    .as_ref()
                    .is_some_and(|r| r.items.iter().any(|i| i.key == key && i.visible))
                {
                    return Err(invalid(
                        "item",
                        tr!(
                            "Choose one of the year's items",
                            "Wähle einen der Posten des Jahres"
                        ),
                    ));
                }
                after.item_key = Some(key.to_string());
                // A share typed by hand stays; one still at the old item's default follows the new item.
                let old_default =
                    amounts::default_work_share(ruleset.as_ref(), doc.item_key.as_deref());
                if doc.work_share == old_default {
                    after.work_share = amounts::default_work_share(ruleset.as_ref(), Some(key));
                }
            }
        },
        DocumentEdit::WorkShare { value } => {
            after.work_share = value
                .trim()
                .trim_end_matches('%')
                .trim()
                .parse::<i64>()
                .ok()
                .filter(|share| (0..=100).contains(share))
                .ok_or_else(|| {
                    invalid(
                        "workShare",
                        tr!(
                            "A share between 0 and 100 %",
                            "Ein Anteil zwischen 0 und 100 %"
                        ),
                    )
                })?;
        }
        DocumentEdit::Note { text } => after.note = text.trim().to_string(),
        DocumentEdit::Invoice { amount, currency } => {
            let code = currency.trim().to_uppercase();
            if code.len() != 3 || !code.chars().all(|c| c.is_ascii_alphabetic()) {
                return Err(invalid(
                    "invoice",
                    tr!(
                        "A three-letter currency code",
                        "Ein dreistelliger Währungscode"
                    ),
                ));
            }
            after.invoice_cents = amount_cents(amount, "invoice")?;
            // A code typed before the amount stays; euro without an amount is the default.
            after.invoice_currency =
                (after.invoice_cents.is_some() || code != "EUR").then_some(code);
        }
        DocumentEdit::UsefulLife { years } => {
            if years.is_some_and(|y| !(1..=50).contains(&y)) {
                return Err(invalid(
                    "usefulLife",
                    tr!("Between 1 and 50 years", "Zwischen 1 und 50 Jahren"),
                ));
            }
            after.useful_life = *years;
        }
        DocumentEdit::Link { line } => {
            let row = db
                .read(|c| statements::transaction_by_id(c, line))?
                .ok_or_else(|| AppError::NotFound(tr!("No line {line}", "Keine Buchung {line}")))?;
            let links = db.read(store::links)?;
            if links
                .iter()
                .any(|l| l.document_id == doc.id && &l.transaction_id == line)
            {
                return Err(invalid(
                    "lines",
                    tr!(
                        "This line is linked already",
                        "Diese Buchung ist schon verknüpft"
                    ),
                ));
            }
            super::refuse_paid_elsewhere(db, line, &doc.id)?;
            changes.push(Change::insert(
                store::LINKS,
                &LinkRow {
                    id: uuid::Uuid::new_v4().to_string(),
                    document_id: doc.id.clone(),
                    transaction_id: row.id.clone(),
                    created_at: now,
                },
            )?);
            if after.pay_date.is_none() {
                after.pay_date = Some(row.value_date.clone());
            }
            after.paid_cents = None;
        }
        DocumentEdit::Unlink { line } => {
            let link = db
                .read(store::links)?
                .into_iter()
                .find(|l| l.document_id == doc.id && &l.transaction_id == line)
                .ok_or_else(|| {
                    AppError::NotFound(tr!(
                        "Line {line} isn't linked",
                        "Buchung {line} ist nicht verknüpft"
                    ))
                })?;
            changes.push(Change::delete(store::LINKS, &link)?);
        }
    }
    write(db, &doc, after, changes, label(change, &title), source)
}

fn write(
    db: &Db,
    before: &DocumentRow,
    after: DocumentRow,
    mut changes: Vec<Change>,
    label: String,
    source: Source,
) -> AppResult<Option<Written>> {
    if &after != before {
        crate::taxyears::refuse_closed(
            db,
            &[before.pay_date.as_deref(), after.pay_date.as_deref()],
        )?;
        changes.push(Change::update(store::DOCUMENTS, before, &after)?);
    }
    if changes.is_empty() {
        return Ok(None);
    }
    db.write(Op::new(label, changes), source).map(Some)
}
