//! A standing invoice (Dauerrechnung) repeats every year from one PDF: each tax year gets its own document, so
//! each year's payments, lock and closing stay its own (ADR 0082). The copies share the PDF's hash.

use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use super::store::{self, DocState, DocumentRow};
use super::{files, title_of};
use crate::db::{Change, Db, Op, Source, Written};
use crate::error::{AppError, AppResult};
use crate::taxrules::model::Ruleset;
use crate::tr;

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct YearCopy {
    pub id: String,
    pub year: i32,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct StandingView {
    /// The year Continue would add; None when the document is excluded, that year has its copy, or there is no
    /// payment date.
    pub next_year: Option<i32>,
    /// The other years using this PDF, oldest first.
    pub others: Vec<YearCopy>,
}

fn year_of(doc: &DocumentRow) -> Option<i32> {
    doc.pay_date.as_deref()?.get(..4)?.parse().ok()
}

/// The documents counting with the same PDF, excluded ones left out.
fn same_pdf_documents(db: &Db, doc: &DocumentRow) -> AppResult<Vec<DocumentRow>> {
    Ok(db
        .read(store::documents)?
        .into_iter()
        .filter(|d| d.file_hash == doc.file_hash && d.state != DocState::Excluded)
        .collect())
}

fn next_year_of(doc: &DocumentRow, same_pdf: &[DocumentRow]) -> Option<i32> {
    let next = year_of(doc)? + 1;
    let taken = same_pdf.iter().any(|d| year_of(d) == Some(next));
    (doc.state != DocState::Excluded && !taken).then_some(next)
}

pub fn view(db: &Db, doc: &DocumentRow) -> AppResult<StandingView> {
    let same_pdf = same_pdf_documents(db, doc)?;
    let mut others: Vec<YearCopy> = same_pdf
        .iter()
        .filter(|d| d.id != doc.id)
        .filter_map(|d| {
            Some(YearCopy {
                id: d.id.clone(),
                year: year_of(d)?,
            })
        })
        .collect();
    others.sort_by_key(|c| c.year);
    Ok(StandingView {
        next_year: next_year_of(doc, &same_pdf),
        others,
    })
}

/// Next year's draft of the invoice: the same PDF, vendor, work share, note and invoice facts, paid from January 1
/// on; an item next year's rules don't offer is left to choose.
fn next_year_draft(
    doc: &DocumentRow,
    year: i32,
    ruleset: Option<&Ruleset>,
    now: i64,
) -> DocumentRow {
    let offered =
        |key: &String| ruleset.is_some_and(|r| r.items.iter().any(|i| &i.key == key && i.visible));
    DocumentRow {
        id: uuid::Uuid::new_v4().to_string(),
        state: DocState::Draft,
        pay_date: Some(format!("{year}-01-01")),
        paid_cents: None,
        item_key: doc.item_key.clone().filter(offered),
        created_at: now,
        finished_at: None,
        excluded_at: None,
        exclude_reason: None,
        ..doc.clone()
    }
}

/// Adds next year's draft of the invoice, its PDF copied to a file of its own; returns the draft's id with the op.
pub fn continue_next_year(
    db: &Db,
    config_dir: &Path,
    id: &str,
    now: i64,
    source: Source,
) -> AppResult<(Written, String)> {
    let doc = db
        .read(|c| store::document_by_id(c, id))?
        .ok_or_else(|| AppError::NotFound(tr!("No document {id}", "Kein Beleg {id}")))?;
    let year = next_year_of(&doc, &same_pdf_documents(db, &doc)?).ok_or_else(|| {
        AppError::InvalidInput(tr!(
            "Next year has this invoice already",
            "Das nächste Jahr hat diese Rechnung schon"
        ))
    })?;
    let ruleset = crate::rules::ruleset_for_year(db, year)?;
    let mut draft = next_year_draft(&doc, year, ruleset.as_ref(), now);
    let docs = db.read(store::documents)?;
    let vendors = db.read(store::vendors)?;
    let bytes = std::fs::read(config_dir.join(&doc.file))?;
    draft.file = files::copy_beside(
        config_dir,
        &files::wanted_base(&draft, &vendors),
        &bytes,
        &draft.file_hash,
        &files::held_by_others(&docs, &draft.id),
    )?;
    let title = title_of(&doc, &vendors);
    let written = db.write(
        Op::new(
            tr!("Continue {title} in {year}", "{title} in {year} fortsetzen"),
            vec![Change::insert(store::DOCUMENTS, &draft)?],
        ),
        source,
    )?;
    Ok((written, draft.id))
}
