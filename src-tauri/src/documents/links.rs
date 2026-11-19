//! Linking a document to the bank line that paid it. A counting invoice owns its lines' decision (ADR 0081):
//! every change of a link or of the invoice's item or state settles its lines again through the rules' recompute.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;

use super::store::{self, DocState, DocumentRow, LinkRow};
use crate::db::{Change, Db};
use crate::error::AppResult;
use crate::rules::apply;
use crate::rules::store::{Action, DecisionRow};

/// The decision each line's counting invoice claims: ANV on its item. An excluded invoice or one without an
/// item claims nothing; of two invoices on one line, the one linked first.
pub fn claims(links: &[LinkRow], docs: &[DocumentRow], now: i64) -> HashMap<String, DecisionRow> {
    let claiming: HashMap<&str, &DocumentRow> = docs
        .iter()
        .filter(|d| d.state != DocState::Excluded && d.item_key.is_some())
        .map(|d| (d.id.as_str(), d))
        .collect();
    let mut oldest_first: Vec<&LinkRow> = links.iter().collect();
    oldest_first.sort_by_key(|l| l.created_at);
    let mut by_line = HashMap::new();
    for link in oldest_first {
        if let Some(doc) = claiming.get(link.document_id.as_str()) {
            by_line
                .entry(link.transaction_id.clone())
                .or_insert_with(|| DecisionRow {
                    id: link.transaction_id.clone(),
                    kind: Action::Anv,
                    item_key: doc.item_key.clone(),
                    subscription_id: None,
                    document_id: Some(doc.id.clone()),
                    rule_id: None,
                    decided_at: now,
                });
        }
    }
    by_line
}

pub fn stored_claims(conn: &Connection, now: i64) -> AppResult<HashMap<String, DecisionRow>> {
    Ok(claims(&store::links(conn)?, &store::documents(conn)?, now))
}

/// The lines that pay a document that counts; the year counts the document instead of the line.
pub fn paying_lines(conn: &Connection) -> AppResult<HashSet<String>> {
    let excluded: HashSet<String> = store::documents(conn)?
        .into_iter()
        .filter(|d| d.state == DocState::Excluded)
        .map(|d| d.id)
        .collect();
    Ok(store::links(conn)?
        .into_iter()
        .filter(|l| !excluded.contains(&l.document_id))
        .map(|l| l.transaction_id)
        .collect())
}

/// The documents as the op leaves them: `doc` in its new state.
fn docs_after(db: &Db, doc: &DocumentRow) -> AppResult<Vec<DocumentRow>> {
    let mut docs = db.read(store::documents)?;
    docs.retain(|d| d.id != doc.id);
    docs.push(doc.clone());
    Ok(docs)
}

/// The decision changes for `lines` once the op leaves the links and documents as given.
fn settle(
    db: &Db,
    links: &[LinkRow],
    docs: &[DocumentRow],
    lines: HashSet<String>,
    now: i64,
) -> AppResult<Vec<Change>> {
    let claims = claims(links, docs, now);
    db.read(|c| apply::settle(c, &claims, &lines, now))
}

pub fn link(db: &Db, doc: &DocumentRow, line_id: &str, now: i64) -> AppResult<Vec<Change>> {
    let row = LinkRow {
        id: uuid::Uuid::new_v4().to_string(),
        document_id: doc.id.clone(),
        transaction_id: line_id.to_string(),
        created_at: now,
    };
    let mut changes = vec![Change::insert(store::LINKS, &row)?];
    let mut links = db.read(store::links)?;
    links.push(row);
    let lines = HashSet::from([line_id.to_string()]);
    changes.extend(settle(db, &links, &docs_after(db, doc)?, lines, now)?);
    Ok(changes)
}

pub fn unlink(db: &Db, doc: &DocumentRow, link: &LinkRow, now: i64) -> AppResult<Vec<Change>> {
    let mut changes = vec![Change::delete(store::LINKS, link)?];
    let mut links = db.read(store::links)?;
    links.retain(|l| l.id != link.id);
    let lines = HashSet::from([link.transaction_id.clone()]);
    changes.extend(settle(db, &links, &docs_after(db, doc)?, lines, now)?);
    Ok(changes)
}

/// The decision changes of the document's lines once its item or state is as in `doc`.
pub fn follow(db: &Db, doc: &DocumentRow, now: i64) -> AppResult<Vec<Change>> {
    let links = db.read(store::links)?;
    let lines: HashSet<String> = links
        .iter()
        .filter(|l| l.document_id == doc.id)
        .map(|l| l.transaction_id.clone())
        .collect();
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    settle(db, &links, &docs_after(db, doc)?, lines, now)
}
