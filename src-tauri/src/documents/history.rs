//! A document's History and a tax year's Log, read from the journal: what was added, changed, linked,
//! unlinked, finished, unlocked, excluded, restored or deleted, and when. Written once, never edited.

use std::collections::BTreeMap;

use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use super::history_entries::{Context, context, entries_of_op};
use super::lifecycle;
use super::store::{self, DocumentRow};
use super::title_of;
use crate::date::{self, DateOrder};
use crate::db::Db;
use crate::error::AppResult;
use crate::settings::NumberFormat;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum HistoryKind {
    Added,
    Changed,
    Linked,
    Unlinked,
    Finished,
    Unlocked,
    Excluded,
    Restored,
    Deleted,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct HistoryEntry {
    pub kind: HistoryKind,
    /// `Vendor: Pixel Print → Pixelforge Ltd.`.
    pub text: String,
    /// `13 Nov 2026, 14:32`.
    pub when: String,
    /// The document it is about, for the year's Log.
    pub document: String,
    pub document_id: String,
}
/// One journal row about a document or one of its links.
pub(super) struct Row {
    pub(super) op: i64,
    pub(super) at: i64,
    pub(super) entity: String,
    pub(super) field: String,
    pub(super) old: Option<Value>,
    pub(super) new: Option<Value>,
}

/// Every journal row about `doc_id`: its own fields and those of its links, oldest first.
fn rows_of(conn: &Connection, doc_id: &str) -> AppResult<Vec<Row>> {
    let quoted = Value::String(doc_id.to_string()).to_string();
    let mut query = conn.prepare(
        "SELECT op, at, entity, field, old, new FROM journal
         WHERE (entity = ?1 AND entity_id = ?2)
            OR (entity = ?3 AND entity_id IN (
                SELECT entity_id FROM journal WHERE entity = ?3 AND field = 'document_id'
                AND (new = ?4 OR old = ?4)))
         ORDER BY seq",
    )?;
    let parse = |text: Option<String>| text.and_then(|t| serde_json::from_str(&t).ok());
    let rows = query.query_map(
        rusqlite::params![store::DOCUMENTS, doc_id, store::LINKS, quoted],
        |row| {
            Ok(Row {
                op: row.get(0)?,
                at: row.get(1)?,
                entity: row.get(2)?,
                field: row.get(3)?,
                old: parse(row.get(4)?),
                new: parse(row.get(5)?),
            })
        },
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn when(at: i64, order: DateOrder) -> String {
    chrono::DateTime::from_timestamp_millis(at)
        .map(|t| {
            let local = t.with_timezone(&chrono::Local);
            format!(
                "{}, {}",
                date::day_month_year(local.date_naive(), order),
                local.format("%H:%M")
            )
        })
        .unwrap_or_default()
}

/// An entry with what orders it: when its op was written, then the op itself.
type Timed = ((i64, i64), HistoryEntry);

/// Newest op first; the entries of one op keep their order.
fn into_newest_first(mut entries: Vec<Timed>) -> Vec<HistoryEntry> {
    entries.sort_by_key(|e| std::cmp::Reverse(e.0));
    entries.into_iter().map(|(_, e)| e).collect()
}

fn history_of(
    db: &Db,
    doc_id: &str,
    title: &str,
    deleted_reason: Option<&str>,
    cx: &Context,
) -> AppResult<Vec<Timed>> {
    let rows = db.read(|c| rows_of(c, doc_id))?;
    let mut by_op: BTreeMap<i64, Vec<&Row>> = BTreeMap::new();
    for row in &rows {
        by_op.entry(row.op).or_default().push(row);
    }
    let mut out = Vec::new();
    for (op, op_rows) in by_op {
        let at = op_rows.first().map_or(0, |r| r.at);
        for (kind, text) in entries_of_op(&op_rows, deleted_reason, cx) {
            out.push((
                (at, op),
                HistoryEntry {
                    kind,
                    text,
                    when: when(at, cx.order),
                    document: title.to_string(),
                    document_id: doc_id.to_string(),
                },
            ));
        }
    }
    Ok(out)
}

/// A document's History, newest first.
pub fn document_history(
    db: &Db,
    doc_id: &str,
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<Vec<HistoryEntry>> {
    let cx = context(db, format, order)?;
    let vendors = db.read(store::vendors)?;
    let title = match db.read(|c| store::document_by_id(c, doc_id))? {
        Some(doc) => title_of(&doc, &vendors),
        None => lifecycle::deletions(db)?
            .into_iter()
            .find(|d| d.document_id == doc_id)
            .map(|d| d.title)
            .unwrap_or_default(),
    };
    Ok(into_newest_first(history_of(
        db, doc_id, &title, None, &cx,
    )?))
}

fn year_of(doc: &DocumentRow) -> Option<i32> {
    doc.pay_date.as_deref()?.get(..4)?.parse().ok()
}

/// Every change to the documents paid in `year`, and those deleted from its folder, newest first.
/// `query` keeps the entries whose text or document contains it.
pub fn year_log(
    db: &Db,
    year: i32,
    query: &str,
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<Vec<HistoryEntry>> {
    let cx = context(db, format, order)?;
    let vendors = db.read(store::vendors)?;
    let mut entries = Vec::new();
    for doc in db.read(store::documents)? {
        if year_of(&doc) == Some(year) {
            entries.extend(history_of(
                db,
                &doc.id,
                &title_of(&doc, &vendors),
                None,
                &cx,
            )?);
        }
    }
    let folder = format!("{}/{year}/", super::files::FOLDER);
    for gone in lifecycle::deletions(db)? {
        if gone.file.starts_with(&folder) {
            entries.extend(history_of(
                db,
                &gone.document_id,
                &gone.title,
                Some(&gone.reason),
                &cx,
            )?);
        }
    }
    let filter = crate::filter::Filter::new(query);
    entries.retain(|(_, e)| filter.keeps([e.text.as_str(), e.document.as_str()]));
    Ok(into_newest_first(entries))
}
