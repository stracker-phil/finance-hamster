//! `hamster.sqlite` and the one write path (ADR 0007, ADR 0012, ADR 0015): every change is an `Op` of row
//! changes, applied by `Db::write` in one transaction with its journal rows, then mirrored to `journal.jsonl`.

pub mod change;
pub mod commands;
mod frozen;
pub mod journal;
pub mod migrations;
mod undo;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};

pub use change::{Change, Row};

use crate::error::{AppError, AppResult};
use crate::tr;
use burrow_core::lock::MutexExt;
use undo::UndoStack;

pub const FILE_NAME: &str = "hamster.sqlite";

/// One change as the owner sees it: a label for the toast, Undo and the Log, and its row changes, applied in
/// order.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Op {
    pub label: String,
    pub changes: Vec<Change>,
}

impl Op {
    pub fn new(label: impl Into<String>, changes: Vec<Change>) -> Self {
        Self {
            label: label.into(),
            changes,
        }
    }

    /// Undoes the op: every change inverted, in reverse order.
    pub fn inverse(&self) -> Op {
        Op {
            label: self.label.clone(),
            changes: self.changes.iter().rev().map(Change::inverse).collect(),
        }
    }

    /// The tables the op touches, each once, for the change event.
    pub fn tables(&self) -> Vec<String> {
        let mut tables: Vec<String> = self.changes.iter().map(|c| c.table().to_string()).collect();
        tables.sort();
        tables.dedup();
        tables
    }
}

/// Where a write came from; the journal records it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Ui,
    Cli,
    Import,
    /// The debug build's demo data.
    Seed,
    /// Hamster's own bookkeeping, such as a tax year started from its rules file.
    App,
    Undo,
    Redo,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Ui => "ui",
            Source::Cli => "cli",
            Source::Import => "import",
            Source::Seed => "seed",
            Source::App => "app",
            Source::Undo => "undo",
            Source::Redo => "redo",
        }
    }

    /// Changes by the owner or an import join the undo history; the rest don't.
    pub fn is_undoable(self) -> bool {
        matches!(self, Source::Ui | Source::Cli | Source::Import)
    }
}

/// What a write did: the tables to announce, and the label to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub label: String,
    pub tables: Vec<String>,
}

/// Creates the file 0600 before SQLite opens it, so its `-wal` and `-shm` files, which take the database
/// file's mode, are private from the start; files from older versions are narrowed too.
fn restrict_to_owner(path: &Path) -> AppResult<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(path)?;
    for suffix in ["", "-wal", "-shm"] {
        let file = PathBuf::from(format!("{}{suffix}", path.display()));
        if file.exists() {
            std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600))?;
        }
    }
    Ok(())
}

/// How long a statement waits for another connection's lock before it fails.
const BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

pub struct Db {
    conn: Mutex<Connection>,
    /// The profile folder the file lives in, with the PDFs that belong to its rows.
    dir: PathBuf,
    journal_path: PathBuf,
    /// The last `seq` in `journal.jsonl`, so a write appends without reading the file; None after a failed
    /// append, and the next write reads the file again.
    mirrored: Mutex<Option<i64>>,
    history: Mutex<UndoStack>,
}

impl Db {
    /// Opens (or creates) the file in `dir`, migrates it and appends journal rows the mirror lacks.
    pub fn open(dir: &Path) -> AppResult<Db> {
        let path = dir.join(FILE_NAME);
        restrict_to_owner(&path)?;
        let mut conn = Connection::open(&path)?;
        conn.busy_timeout(BUSY_TIMEOUT)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        migrations::migrate(&mut conn)?;
        let journal_path = dir.join(journal::FILE_NAME);
        let mirrored = journal::catch_up(&conn, &journal_path)
            .inspect_err(|e| log::warn!("Couldn't bring journal.jsonl up to date: {:?}", e.kind()))
            .ok();
        Ok(Db {
            conn: Mutex::new(conn),
            dir: dir.to_path_buf(),
            journal_path,
            mirrored: Mutex::new(mirrored),
            history: Mutex::new(UndoStack::default()),
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Hands the connection to a read; every write goes through `write`.
    pub fn read<T>(&self, read: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
        read(&self.conn.lock_unpoisoned())
    }

    /// Applies `op` and its journal rows in one transaction; nothing changes when any part fails. A write from
    /// the owner or an import becomes the newest undoable change.
    pub fn write(&self, op: Op, source: Source) -> AppResult<Written> {
        // Locked while the op is applied (history first, then the connection), so the undo stack holds the
        // ops in the order they were written.
        let mut history = self.history.lock_unpoisoned();
        let written = self.apply(&op, source)?;
        if source.is_undoable() {
            history.push(op);
        }
        Ok(written)
    }

    /// Builds the op from the rows as they are and applies it with no write in between: for a change allowed
    /// only while a condition on other rows holds.
    pub fn write_with(
        &self,
        source: Source,
        build: impl FnOnce(&Connection) -> AppResult<Op>,
    ) -> AppResult<Written> {
        let mut history = self.history.lock_unpoisoned();
        let mut conn = self.conn.lock_unpoisoned();
        let op = build(&conn)?;
        let written = self.apply_locked(&mut conn, &op, source)?;
        if source.is_undoable() {
            history.push(op);
        }
        Ok(written)
    }

    /// Undoes the newest change as a new, journaled op; `None` when there is nothing to undo.
    pub fn undo(&self) -> AppResult<Option<Written>> {
        // Locked from picking the op to marking it, so two undos at once never invert the same op.
        let mut history = self.history.lock_unpoisoned();
        let Some(op) = history.last_done().cloned() else {
            return Ok(None);
        };
        let written = self.apply(&op.inverse(), Source::Undo)?;
        history.mark_undone();
        Ok(Some(written))
    }

    /// Applies the newest undone change again; `None` when there is nothing to redo.
    pub fn redo(&self) -> AppResult<Option<Written>> {
        let mut history = self.history.lock_unpoisoned();
        let Some(op) = history.last_undone().cloned() else {
            return Ok(None);
        };
        let written = self.apply(&op, Source::Redo)?;
        history.mark_redone();
        Ok(Some(written))
    }

    /// Appends the new journal rows to `journal.jsonl`; a failure leaves them for the next write.
    fn mirror(&self, conn: &Connection) {
        let mut mirrored = self.mirrored.lock_unpoisoned();
        let appended = match *mirrored {
            Some(seq) => journal::append_after(conn, &self.journal_path, seq),
            None => journal::catch_up(conn, &self.journal_path),
        };
        *mirrored = appended
            .inspect_err(|e| {
                log::warn!(
                    "Couldn't append to journal.jsonl; the next write tries again: {:?}",
                    e.kind()
                )
            })
            .ok();
    }

    fn apply(&self, op: &Op, source: Source) -> AppResult<Written> {
        self.apply_locked(&mut self.conn.lock_unpoisoned(), op, source)
    }

    fn apply_locked(&self, conn: &mut Connection, op: &Op, source: Source) -> AppResult<Written> {
        if op.changes.is_empty() {
            return Err(AppError::InvalidInput(tr!(
                "Nothing to change",
                "Nichts zu ändern"
            )));
        }
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut fields = Vec::new();
        for change in &op.changes {
            frozen::check(&tx, change)?;
            change.apply(&tx)?;
            fields.extend(change.fields());
        }
        let header = journal::OpHeader {
            label: &op.label,
            source: source.as_str(),
            at: chrono::Utc::now().timestamp_millis(),
        };
        journal::record(&tx, &header, &fields)?;
        tx.commit()?;
        self.mirror(conn);
        Ok(Written {
            label: op.label.clone(),
            tables: op.tables(),
        })
    }
}
