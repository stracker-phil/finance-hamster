//! Where a document's PDF lives: a draft with a payment date sits at `docs/<year>/<yyyy-mm-dd>-<vendor>.pdf`,
//! one without in `docs/inbox/` under its original name; a finished document never moves.
//!
//! Edits never change the `file` column: after every write `relocate` moves the drafts' files to where their
//! current facts say and records the new paths in an op of its own. Undoing an edit therefore moves the file
//! back on the next `relocate`, and no undo can leave a path pointing at nothing.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::store::{self, DocState, DocumentRow, VendorRow};
use crate::db::{Change, Db, Op, Source, Written};
use crate::error::{AppError, AppResult};
use crate::statements::import::slug;
use crate::store::write_private_file;
use crate::tr;
use burrow_core::fs::create_private_dir;

pub const FOLDER: &str = "docs";
const INBOX: &str = "docs/inbox";

fn stem(name: &str) -> &str {
    Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name)
}

/// The path the document's facts ask for, without collisions resolved.
pub fn wanted_base(doc: &DocumentRow, vendors: &[VendorRow]) -> String {
    let Some((date, year)) = doc.pay_date.as_deref().and_then(|d| Some((d, d.get(..4)?))) else {
        return format!("{INBOX}/{}", doc.original_name);
    };
    let name = doc
        .vendor_id
        .as_ref()
        .and_then(|id| vendors.iter().find(|v| &v.id == id))
        .map_or_else(|| slug(stem(&doc.original_name)), |v| slug(&v.name));
    format!("{FOLDER}/{year}/{date}-{name}.pdf")
}

pub fn same_file(path: &Path, hash: &str) -> bool {
    std::fs::read(path).is_ok_and(|bytes| crate::statements::file_hash(&bytes) == hash)
}

/// `base`, numbered before the extension when another file holds the name; a file with the same bytes is free
/// unless `held` names it.
fn free_name(config_dir: &Path, base: &str, hash: &str, held: &HashSet<String>) -> String {
    let (head, ext) = match base.rsplit_once('.') {
        Some((head, ext)) if !head.ends_with('/') => (head.to_string(), format!(".{ext}")),
        _ => (base.to_string(), String::new()),
    };
    let mut name = base.to_string();
    let mut n = 2;
    loop {
        let path = config_dir.join(&name);
        if !held.contains(&name) && (!path.exists() || same_file(&path, hash)) {
            return name;
        }
        name = format!("{head}-{n}{ext}");
        n += 1;
    }
}

fn ensure_parent(path: &Path) -> AppResult<()> {
    if let Some(dir) = path.parent() {
        create_private_dir(dir)?;
    }
    Ok(())
}

/// Copies a new document's bytes into the inbox; returns its relative path.
pub fn copy_in(
    config_dir: &Path,
    original_name: &str,
    bytes: &[u8],
    hash: &str,
) -> AppResult<String> {
    copy_to(config_dir, &format!("{INBOX}/{original_name}"), bytes, hash)
}

/// Copies bytes to the relative path `base`, numbered when another file holds the name; returns the path.
pub fn copy_to(config_dir: &Path, base: &str, bytes: &[u8], hash: &str) -> AppResult<String> {
    copy_beside(config_dir, base, bytes, hash, &HashSet::new())
}

/// Like `copy_to`, never onto a file another document holds.
pub fn copy_beside(
    config_dir: &Path,
    base: &str,
    bytes: &[u8],
    hash: &str,
    held: &HashSet<String>,
) -> AppResult<String> {
    let name = free_name(config_dir, base, hash, held);
    let path = config_dir.join(&name);
    if !path.exists() {
        write_private_file(&path, bytes)?;
    }
    Ok(name)
}

/// The hash of every file under `docs/`, read once for a check of many documents.
pub fn stored_hashes(config_dir: &Path) -> HashSet<String> {
    fn walk(dir: &Path, hashes: &mut HashSet<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, hashes);
            } else if let Ok(bytes) = std::fs::read(&path) {
                hashes.insert(crate::statements::file_hash(&bytes));
            }
        }
    }
    let mut hashes = HashSet::new();
    walk(&config_dir.join(FOLDER), &mut hashes);
    hashes
}

/// The file with `hash` somewhere under `docs/`, leaving out the files `held` names.
fn find_unheld(config_dir: &Path, hash: &str, held: &HashSet<String>) -> Option<PathBuf> {
    fn walk(root: &Path, dir: &Path, hash: &str, held: &HashSet<String>) -> Option<PathBuf> {
        for entry in std::fs::read_dir(dir).ok()?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = walk(root, &path, hash, held) {
                    return Some(found);
                }
                continue;
            }
            let relative = path.strip_prefix(root).ok().and_then(Path::to_str);
            if !relative.is_some_and(|r| held.contains(r)) && same_file(&path, hash) {
                return Some(path);
            }
        }
        None
    }
    walk(config_dir, &config_dir.join(FOLDER), hash, held)
}

/// Where a file is: its stored path, or wherever its hash turns up under `docs/` outside `held`.
fn source_of(config_dir: &Path, file: &str, hash: &str, held: &HashSet<String>) -> Option<PathBuf> {
    let stored = config_dir.join(file);
    if same_file(&stored, hash) {
        Some(stored)
    } else {
        find_unheld(config_dir, hash, held)
    }
}

/// The files of every document but `except`.
pub fn held_by_others(docs: &[DocumentRow], except: &str) -> HashSet<String> {
    docs.iter()
        .filter(|d| d.id != except)
        .map(|d| d.file.clone())
        .collect()
}

fn move_file(from: &Path, to: &Path) -> AppResult<()> {
    if from != to {
        ensure_parent(to)?;
        std::fs::rename(from, to)?;
    }
    Ok(())
}

/// Moves the file stored as `file` to `base`, numbered when another file or `held` takes the name; the new
/// path, or None when it is in place already.
pub fn move_to(
    config_dir: &Path,
    file: &str,
    hash: &str,
    base: &str,
    held: &HashSet<String>,
) -> AppResult<Option<String>> {
    if base == file {
        return Ok(None);
    }
    let from = source_of(config_dir, file, hash, held)
        .ok_or_else(|| AppError::NotFound(tr!("The file is missing", "Die Datei fehlt")))?;
    let name = free_name(config_dir, base, hash, held);
    if name == file {
        return Ok(None);
    }
    move_file(&from, &config_dir.join(&name))?;
    Ok(Some(name))
}

/// Moves every draft's file to where its facts say; None when every file is in place.
pub fn relocate(db: &Db, config_dir: &Path) -> AppResult<Option<Written>> {
    let vendors = db.read(store::vendors)?;
    let docs = db.read(store::documents)?;
    let mut changes = Vec::new();
    for doc in &docs {
        if doc.state != DocState::Draft {
            continue;
        }
        let base = wanted_base(doc, &vendors);
        let held = held_by_others(&docs, &doc.id);
        let name = match move_to(config_dir, &doc.file, &doc.file_hash, &base, &held) {
            Ok(Some(name)) => name,
            Ok(None) => continue,
            Err(e) => {
                log::warn!(
                    "Couldn't move the file of document {}: {:?}",
                    doc.id,
                    e.kind()
                );
                continue;
            }
        };
        let moved = DocumentRow {
            file: name,
            ..doc.clone()
        };
        changes.push(Change::update(store::DOCUMENTS, doc, &moved)?);
    }
    if changes.is_empty() {
        return Ok(None);
    }
    db.write(
        Op::new(
            tr!("Move Document Files", "Beleg-Dateien verschieben"),
            changes,
        ),
        Source::App,
    )
    .map(Some)
}
