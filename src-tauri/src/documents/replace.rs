//! Replace PDF: a draft keeps its facts, links and history and takes another file, for a scan with a page too
//! many. The new file goes beside the old one, which stays where it is, so undo only swaps the paths back.

use std::collections::HashSet;
use std::path::Path;

use super::store::{self, DocumentRow};
use super::view::editable;
use super::{files, title_of};
use crate::db::{Change, Db, Op, Source, Written};
use crate::error::{AppError, AppResult};
use crate::tr;

pub fn replace_pdf(
    db: &Db,
    config_dir: &Path,
    id: &str,
    bytes: &[u8],
    original_name: &str,
    source: Source,
) -> AppResult<Written> {
    let doc = db
        .read(|c| store::document_by_id(c, id))?
        .ok_or_else(|| AppError::NotFound(tr!("No document {id}", "Kein Beleg {id}")))?;
    editable(&doc)?;
    if !bytes.starts_with(b"%PDF") {
        return Err(AppError::InvalidInput(tr!(
            "{original_name} isn't a PDF",
            "{original_name} ist kein PDF"
        )));
    }
    let hash = crate::statements::file_hash(bytes);
    let vendors = db.read(store::vendors)?;
    if hash == doc.file_hash {
        return Err(AppError::InvalidInput(tr!(
            "That is already this document's PDF",
            "Das ist schon das PDF dieses Belegs"
        )));
    }
    if let Some(other) = db.read(|c| store::document_by_hash(c, &hash))? {
        let other_title = title_of(&other, &vendors);
        return Err(AppError::InvalidInput(tr!(
            "That PDF belongs to {other_title}",
            "Dieses PDF gehört zu {other_title}"
        )));
    }
    // Every document's file, this one's too: the old file keeps its name.
    let held: HashSet<String> = db
        .read(store::documents)?
        .into_iter()
        .map(|d| d.file)
        .collect();
    let file = files::copy_beside(config_dir, &doc.file, bytes, &hash, &held)?;
    let replaced = DocumentRow {
        file,
        file_hash: hash,
        original_name: original_name.to_string(),
        ..doc.clone()
    };
    let title = title_of(&doc, &vendors);
    // A refused write (a closed year) leaves the copy unheld; a later replace with the same bytes reuses it.
    db.write(
        Op::new(
            tr!("Replace PDF of {title}", "PDF von {title} ersetzen"),
            vec![Change::update(store::DOCUMENTS, &doc, &replaced)?],
        ),
        source,
    )
}
