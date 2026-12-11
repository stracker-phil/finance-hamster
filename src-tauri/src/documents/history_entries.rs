//! How a document's journal rows read as History entries: names for the ids they hold and one line per change.

use std::collections::HashMap;

use serde_json::Value;

use super::history::{HistoryKind, Row};
use super::store;
use crate::date::{self, DateOrder};
use crate::db::Db;
use crate::error::AppResult;
use crate::i18n::Text;
use crate::money::{Money, format_money};
use crate::review::title_of as transaction_title;
use crate::settings::NumberFormat;
use crate::statements::store as statements;
use crate::tr;

/// Names for the ids journal rows hold, and how values read.
pub(super) struct Context {
    vendors: HashMap<String, String>,
    /// Item labels by key, from every tax year's rules (keys stay the same across years).
    items: HashMap<String, String>,
    lines: HashMap<String, String>,
    format: NumberFormat,
    pub(super) order: DateOrder,
}

impl Context {
    fn value(&self, field: &str, value: Option<&Value>) -> String {
        let Some(value) = value.filter(|v| !v.is_null() && v.as_str() != Some("")) else {
            return "—".into();
        };
        match (field, value) {
            ("vendor_id", Value::String(id)) => self
                .vendors
                .get(id)
                .cloned()
                .unwrap_or_else(|| tr!("a vendor", "ein Händler")),
            ("pay_date" | "invoice_date", Value::String(text)) => date::parse(text)
                .map(|d| date::day_month_year(d, self.order))
                .unwrap_or_else(|| text.clone()),
            ("paid_cents" | "invoice_cents", Value::Number(n)) => n
                .as_i64()
                .map(|c| format_money(&Money::eur(c), self.format).replace('€', ""))
                .unwrap_or_default(),
            ("item_key", Value::String(key)) => {
                self.items.get(key).cloned().unwrap_or_else(|| key.clone())
            }
            ("work_share", Value::Number(n)) => format!("{n} %"),
            (_, Value::String(text)) => text.clone(),
            (_, other) => other.to_string(),
        }
    }
}

const FIELD_NAMES: [(&str, Text); 9] = [
    ("pay_date", Text::new("Payment date", "Zahlungsdatum")),
    ("paid_cents", Text::new("Paid", "Bezahlt")),
    ("vendor_id", Text::new("Vendor", "Händler")),
    ("item_key", Text::new("Item", "Posten")),
    ("work_share", Text::new("Work share", "Beruflicher Anteil")),
    ("note", Text::new("Note", "Notiz")),
    (
        "invoice_cents",
        Text::new("Invoice amount", "Rechnungsbetrag"),
    ),
    (
        "invoice_currency",
        Text::new("Invoice currency", "Rechnungswährung"),
    ),
    ("invoice_date", Text::new("Invoice date", "Rechnungsdatum")),
];

fn document_entries(
    rows: &[&Row],
    deleted_reason: Option<&str>,
    cx: &Context,
) -> Vec<(HistoryKind, String)> {
    let field = |name: &str| rows.iter().copied().find(|r| r.field == name);
    if let Some(id) = field("id") {
        return match (&id.old, &id.new) {
            (None, _) => vec![(HistoryKind::Added, tr!("Added", "Hinzugefügt"))],
            (_, None) => vec![(
                HistoryKind::Deleted,
                deleted_reason.map_or_else(
                    || tr!("Deleted", "Gelöscht"),
                    |r| tr!("Deleted: {r}", "Gelöscht: {r}"),
                ),
            )],
            _ => Vec::new(),
        };
    }
    let mut out = Vec::new();
    if let Some(state) = field("state") {
        let text = |v: &Option<Value>| {
            v.as_ref()
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let (from, to) = (text(&state.old), text(&state.new));
        let reason = field("exclude_reason")
            .and_then(|r| r.new.as_ref().and_then(Value::as_str))
            .map(|r| format!(": {r}"))
            .unwrap_or_default();
        out.push(match (from.as_str(), to.as_str()) {
            (_, "finished") => (HistoryKind::Finished, tr!("Finished", "Fertig")),
            ("finished", "draft") => (HistoryKind::Unlocked, tr!("Unlocked", "Entsperrt")),
            (_, "excluded") => (
                HistoryKind::Excluded,
                tr!("Excluded{reason}", "Ausgeschlossen{reason}"),
            ),
            ("excluded", _) => (HistoryKind::Restored, tr!("Restored", "Wiederhergestellt")),
            _ => (
                HistoryKind::Changed,
                tr!("State: {from} → {to}", "Status: {from} → {to}"),
            ),
        });
    }
    if field("file_hash").is_some() {
        out.push((HistoryKind::Changed, tr!("PDF replaced", "PDF ersetzt")));
    }
    for (name, label) in FIELD_NAMES {
        if let Some(r) = field(name) {
            out.push((
                HistoryKind::Changed,
                format!(
                    "{}: {} → {}",
                    label.get(),
                    cx.value(name, r.old.as_ref()),
                    cx.value(name, r.new.as_ref())
                ),
            ));
        }
    }
    out
}

fn link_entries(rows: &[&Row], cx: &Context) -> Vec<(HistoryKind, String)> {
    let line = |v: &Option<Value>| {
        v.as_ref()
            .and_then(Value::as_str)
            .and_then(|id| cx.lines.get(id).cloned())
            .unwrap_or_else(|| tr!("a bank line", "eine Buchung"))
    };
    rows.iter()
        .filter(|r| r.field == "transaction_id")
        .filter_map(|link| match (&link.old, &link.new) {
            (None, Some(_)) => Some((
                HistoryKind::Linked,
                tr!("Linked {}", "Verknüpft: {}", line(&link.new)),
            )),
            (Some(_), None) => Some((
                HistoryKind::Unlinked,
                tr!("Unlinked {}", "Verknüpfung gelöst: {}", line(&link.old)),
            )),
            _ => None,
        })
        .collect()
}

pub(super) fn entries_of_op(
    rows: &[&Row],
    deleted_reason: Option<&str>,
    cx: &Context,
) -> Vec<(HistoryKind, String)> {
    let of = |entity: &str| -> Vec<&Row> {
        rows.iter()
            .copied()
            .filter(|r| r.entity == entity)
            .collect()
    };
    let mut out = document_entries(&of(store::DOCUMENTS), deleted_reason, cx);
    out.extend(link_entries(&of(store::LINKS), cx));
    out
}

pub(super) fn context(db: &Db, format: NumberFormat, order: DateOrder) -> AppResult<Context> {
    let vendors = db
        .read(store::vendors)?
        .into_iter()
        .map(|v| (v.id, v.name))
        .collect();
    let lines = db
        .read(statements::all_transactions)?
        .into_iter()
        .map(|t| {
            let label = format!(
                "{} · {}",
                transaction_title(&t),
                format_money(&Money::eur(t.cents), format)
            );
            (t.id, label)
        })
        .collect();
    let mut items = HashMap::new();
    for row in db.read(crate::taxyears::rows)? {
        let Ok(ruleset) = serde_json::from_str::<crate::taxrules::model::Ruleset>(&row.rules)
        else {
            continue;
        };
        for item in &ruleset.items {
            items
                .entry(item.key.clone())
                .or_insert_with(|| item.display_label().to_string());
        }
    }
    Ok(Context {
        vendors,
        items,
        lines,
        format,
        order,
    })
}
