//! Where an other document's PDF lives: `docs/other/<yyyy-mm-dd>-<title>.pdf`, or `docs/other/<title>.pdf`
//! without a date. Like the invoices' drafts (`documents::files`), edits never change the `file` column:
//! `relocate` moves the files after every write in an op of its own, so an undone edit moves the file back.

use std::collections::HashSet;
use std::path::Path;

use super::{OTHERS, OtherRow, others};
use crate::db::{Change, Db, Op, Source, Written};
use crate::documents::files::{self, FOLDER};
use crate::error::AppResult;
use crate::statements::import::slug;
use crate::tr;

/// The title as a file name; `slug` names a title without letters or digits after an account.
pub fn name_of(title: &str) -> String {
    if title.chars().any(char::is_alphanumeric) {
        slug(title)
    } else {
        "document".to_string()
    }
}

/// The path the document's title and date ask for, without collisions resolved.
pub fn wanted_base(row: &OtherRow) -> String {
    let name = name_of(&row.title);
    match &row.date {
        Some(date) => format!("{FOLDER}/other/{date}-{name}.pdf"),
        None => format!("{FOLDER}/other/{name}.pdf"),
    }
}

/// Moves every other document's file to where its title and date say; None when every file is in place.
pub fn relocate(db: &Db, config_dir: &Path) -> AppResult<Option<Written>> {
    let mut rows = db.read(others)?;
    // The older document keeps a name two of them ask for.
    rows.sort_by_key(|r| r.created_at);
    let mut changes = Vec::new();
    for row in &rows {
        let held: HashSet<String> = rows
            .iter()
            .filter(|r| r.id != row.id)
            .map(|r| r.file.clone())
            .collect();
        match files::move_to(
            config_dir,
            &row.file,
            &row.file_hash,
            &wanted_base(row),
            &held,
        ) {
            Ok(Some(file)) => {
                let moved = OtherRow {
                    file,
                    ..row.clone()
                };
                changes.push(Change::update(OTHERS, row, &moved)?);
            }
            Ok(None) => {}
            Err(e) => log::warn!(
                "Couldn't move the file of other document {}: {:?}",
                row.id,
                e.kind()
            ),
        }
    }
    if changes.is_empty() {
        return Ok(None);
    }
    db.write(
        Op::new(
            tr!("Move Document Files", "Dokument-Dateien verschieben"),
            changes,
        ),
        Source::App,
    )
    .map(Some)
}
