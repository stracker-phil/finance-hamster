//! Linking a document to the bank line that paid it (ADR 0080). A line still waiting in Review becomes that
//! invoice's ANV, the decision follows the invoice's item, and unlinking takes it back; a line decided before keeps
//! its decision.

use super::store::{self, DocumentRow, LinkRow};
use crate::db::{Change, Db};
use crate::error::AppResult;
use crate::rules::store::{self as rules_store, Action, DECISIONS, DecisionRow};

/// The link, and ANV on the invoice's item for an undecided line; no decision while the invoice has no item.
pub fn link(db: &Db, doc: &DocumentRow, line_id: &str, now: i64) -> AppResult<Vec<Change>> {
    let row = LinkRow {
        id: uuid::Uuid::new_v4().to_string(),
        document_id: doc.id.clone(),
        transaction_id: line_id.to_string(),
        created_at: now,
    };
    let mut changes = vec![Change::insert(store::LINKS, &row)?];
    let undecided = !db.read(rules_store::decisions)?.contains_key(line_id);
    if let Some(item_key) = doc.item_key.clone().filter(|_| undecided) {
        let decision = DecisionRow {
            id: line_id.to_string(),
            kind: Action::Anv,
            item_key: Some(item_key),
            subscription_id: None,
            document_id: Some(doc.id.clone()),
            rule_id: None,
            decided_at: now,
        };
        changes.push(Change::insert(DECISIONS, &decision)?);
    }
    Ok(changes)
}

/// Removes the link and the decision it made, so the line waits in Review again.
pub fn unlink(db: &Db, link: &LinkRow) -> AppResult<Vec<Change>> {
    let mut changes = vec![Change::delete(store::LINKS, link)?];
    let made = db
        .read(rules_store::decisions)?
        .remove(&link.transaction_id)
        .filter(|d| d.document_id.as_deref() == Some(link.document_id.as_str()));
    if let Some(decision) = made {
        changes.push(Change::delete(DECISIONS, &decision)?);
    }
    Ok(changes)
}

/// The invoice's lines move to its new item; without an item they wait in Review again.
pub fn follow_item(db: &Db, doc_id: &str, item_key: Option<&str>) -> AppResult<Vec<Change>> {
    db.read(rules_store::decisions)?
        .into_values()
        .filter(|d| d.document_id.as_deref() == Some(doc_id))
        .map(|before| match item_key {
            Some(key) => {
                let after = DecisionRow {
                    item_key: Some(key.to_string()),
                    ..before.clone()
                };
                Change::update(DECISIONS, &before, &after)
            }
            None => Change::delete(DECISIONS, &before),
        })
        .collect()
}
