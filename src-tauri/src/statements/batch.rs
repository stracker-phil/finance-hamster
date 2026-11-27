//! A batch PDF: several statements in one file, each stored as a PDF of its own pages and all imported as one op
//! (ADR 0076).

use std::ops::Range;
use std::path::{Path, PathBuf};

use super::check::{self, Chain, Previous};
use super::deciding::DecisionInputs;
use super::import::{self, Pending, Prepared, number_label};
use super::parse::{self, model::ParsedStatement};
use super::preview::{self, ChainKind, ImportPreview};
use crate::accounts::{self, AccountRow};
use crate::date::{self, DateOrder};
use crate::db::{Db, Op, Source, Written};
use crate::error::{AppError, AppResult};
use crate::money::format_plain;
use crate::platform::pdf::Pdf;
use crate::settings::NumberFormat;
use crate::{tr, tr_plural};

/// How many statement numbers a sentence names before it only counts the rest.
const NAMED: usize = 5;

/// Reads a file of one statement or many; refuses the whole file when one of its statements fails. Statements
/// already imported are left out.
pub fn prepare(db: &Db, config_dir: &Path, bytes: Vec<u8>) -> AppResult<Prepared> {
    let pdf = Pdf::from_bytes(&bytes)?;
    let pages = pdf.text_pages()?;
    let ranges = parse::split(&pages);
    if ranges.len() < 2 {
        return import::prepare_pages(db, config_dir, bytes, &pages).map(Prepared::from);
    }
    let accounts = db.read(accounts::rows)?;
    let mut statements: Vec<Pending> = Vec::new();
    let mut skipped = Vec::new();
    for range in ranges {
        let first = range.start + 1;
        let parsed =
            import::parse_checked(&pages[range.clone()]).map_err(|e| from_page(first, e))?;
        let account =
            import::account_for(&accounts, &parsed.iban).map_err(|e| from_page(first, e))?;
        let repeated = statements.iter().any(|p| {
            p.account.id == account.id
                && (p.parsed.year, p.parsed.number) == (parsed.year, parsed.number)
        });
        if repeated || import::is_imported(db, &account, &parsed)? {
            skipped.push(number_label(parsed.number, parsed.year));
            continue;
        }
        let (bytes, parsed) = copy_checked(&pdf, range.clone(), &parsed)?;
        let hash = super::file_hash(&bytes);
        let file = import::free_file(config_dir, &account, &parsed, &hash, &statements);
        statements.push(Pending {
            bytes,
            hash,
            pages: range.len() as u32,
            parsed,
            account,
            file,
        });
    }
    if statements.is_empty() {
        let n = skipped.len();
        return Err(AppError::InvalidInput(tr!(
            "All {n} statements in this file are already imported",
            "Alle {n} Kontoauszüge in dieser Datei sind schon importiert"
        )));
    }
    statements.sort_by_key(|p| (p.account.name.clone(), p.parsed.year, p.parsed.number));
    Ok(Prepared {
        statements,
        skipped,
    })
}

/// The pages in `range` as a PDF of their own, and the statement read from that copy: it is the file Hamster
/// keeps, so line references point into it. PDFKit writes the pages anew and may break a line in two; a copy that
/// reads as anything but the same statement is refused.
fn copy_checked(
    pdf: &Pdf,
    range: Range<usize>,
    batch: &ParsedStatement,
) -> AppResult<(Vec<u8>, ParsedStatement)> {
    let first = range.start + 1;
    let bytes = pdf.extract(range)?;
    let copy = import::parse_checked(&Pdf::from_bytes(&bytes)?.text_pages()?).ok();
    match copy {
        Some(copy) if without_rows(&copy) == without_rows(batch) => Ok((bytes, copy)),
        _ => Err(AppError::Internal(tr!(
            "The statement from page {first} didn't copy cleanly; nothing was imported",
            "Der Kontoauszug ab Seite {first} ließ sich nicht sauber kopieren; nichts wurde importiert"
        ))),
    }
}

fn without_rows(statement: &ParsedStatement) -> ParsedStatement {
    let mut out = statement.clone();
    for line in &mut out.lines {
        line.row = 0;
    }
    out
}

/// Names the statement a batch's error is about by its first page.
fn from_page(first: usize, e: AppError) -> AppError {
    match e {
        AppError::InvalidInput(message) => AppError::InvalidInput(tr!(
            "The statement from page {first}: {message}",
            "Der Kontoauszug ab Seite {first}: {message}"
        )),
        e => e,
    }
}

/// `Nr. 001/2026, Nr. 002/2026 and 3 more`.
fn listed(labels: &[String]) -> String {
    let named = labels[..labels.len().min(NAMED)].join(", ");
    match labels.len().saturating_sub(NAMED) {
        0 => named,
        more => tr!("{named} and {more} more", "{named} und {more} weitere"),
    }
}

/// The labels of the statements that don't continue the one before, from the account's imported statements or
/// the batch's own.
fn gaps(db: &Db, statements: &[Pending]) -> AppResult<Vec<String>> {
    let mut out = Vec::new();
    for (i, pending) in statements.iter().enumerate() {
        let p = &pending.parsed;
        let in_batch = statements[..i]
            .last()
            .filter(|before| before.account.id == pending.account.id)
            .map(|before| Previous {
                number: before.parsed.number,
                year: before.parsed.year,
                new_balance: before.parsed.new_balance,
            });
        let imported = preview::previous(db, &pending.account.id, p)?;
        let previous = in_batch
            .into_iter()
            .chain(imported)
            .max_by_key(|q| (q.year, q.number));
        if !matches!(
            check::chain(previous.as_ref(), p),
            Chain::First | Chain::Continues
        ) {
            out.push(number_label(p.number, p.year));
        }
    }
    Ok(out)
}

/// `Nr. 008/2026 – Nr. 010/2026`, the lowest number to the highest.
fn span(statements: &[Pending]) -> String {
    let numbers = statements.iter().map(|p| (p.parsed.year, p.parsed.number));
    match (numbers.clone().min(), numbers.max()) {
        (Some((y1, n1)), Some((y2, n2))) => {
            format!("{} – {}", number_label(n1, y1), number_label(n2, y2))
        }
        _ => String::new(),
    }
}

/// The accounts in the order of their first statement, each once.
fn accounts_of(statements: &[Pending]) -> Vec<&AccountRow> {
    let mut out: Vec<&AccountRow> = Vec::new();
    for pending in statements {
        if !out.iter().any(|a| a.id == pending.account.id) {
            out.push(&pending.account);
        }
    }
    out
}

/// Each account's first old balance → last new balance.
fn balances(statements: &[Pending], accounts: &[&AccountRow], format: NumberFormat) -> String {
    accounts
        .iter()
        .filter_map(|account| {
            let own = || statements.iter().filter(|p| p.account.id == account.id);
            Some(format!(
                "{} → {}",
                format_plain(own().next()?.parsed.old_balance, format),
                format_plain(own().next_back()?.parsed.new_balance, format)
            ))
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

fn chain_status(gaps: &[String]) -> (ChainKind, String, String) {
    if gaps.is_empty() {
        return (
            ChainKind::Continues,
            tr!(
                "The statements continue without a gap",
                "Die Kontoauszüge schließen lückenlos an"
            ),
            tr!(
                "Each old balance equals the new balance before it.",
                "Jeder alte Saldo entspricht dem neuen Saldo davor."
            ),
        );
    }
    let g = gaps.len();
    let list = listed(gaps);
    (
        ChainKind::Gap,
        tr_plural!(
            g,
            "A statement has a gap before it",
            "{g} statements have a gap before them",
            "Vor einem Kontoauszug ist eine Lücke",
            "Vor {g} Kontoauszügen ist eine Lücke"
        ),
        tr!(
            "Before {list}; they import, and the account shows the gaps.",
            "Vor {list}; sie werden importiert, und das Konto zeigt die Lücken."
        ),
    )
}

fn skipped_note(skipped: &[String]) -> Option<String> {
    if skipped.is_empty() {
        return None;
    }
    let k = skipped.len();
    let list = listed(skipped);
    Some(tr_plural!(
        k,
        "{list} is already imported and left out.",
        "{k} are already imported and left out: {list}.",
        "{list} ist schon importiert und wird ausgelassen.",
        "{k} sind schon importiert und werden ausgelassen: {list}."
    ))
}

/// The Import sheet for the file: one statement gets the single-statement preview, several are summed up.
pub fn preview(
    db: &Db,
    token: String,
    file_name: String,
    prepared: &Prepared,
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<ImportPreview> {
    let all = &prepared.statements;
    if let ([single], []) = (all.as_slice(), prepared.skipped.as_slice()) {
        return preview::preview(db, token, file_name, single, format, order);
    }
    let n = all.len();
    let pages: u32 = all.iter().map(|p| p.pages).sum();
    let from = all.iter().map(|p| p.parsed.from).min().unwrap_or_default();
    let to = all.iter().map(|p| p.parsed.to).max().unwrap_or_default();
    let counted = tr_plural!(
        n,
        "{n} statement",
        "{n} statements",
        "{n} Kontoauszug",
        "{n} Kontoauszüge"
    );
    let page_count = tr_plural!(
        pages,
        "{pages} page",
        "{pages} pages",
        "{pages} Seite",
        "{pages} Seiten"
    );
    let accounts = accounts_of(all);
    let (chain, chain_title, chain_detail) = chain_status(&gaps(db, all)?);
    Ok(ImportPreview {
        token,
        file_name,
        summary: format!(
            "{counted} · {} · {page_count} · {} – {}",
            span(all),
            date::day_month(from, order),
            date::day_month_year(to, order)
        ),
        account_name: accounts
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        statements: n as u32,
        skipped: skipped_note(&prepared.skipped),
        lines: all.iter().map(|p| p.parsed.lines.len() as u32).sum(),
        balance: balances(all, &accounts, format),
        chain,
        chain_title,
        chain_detail,
        file: all.first().map(|p| p.file.clone()).unwrap_or_default(),
    })
}

/// Copies each statement's PDF and stores them all as one op; the files it copied go again when the op fails.
pub fn commit(
    db: &Db,
    config_dir: &Path,
    prepared: Prepared,
    now: i64,
    source: Source,
) -> AppResult<Written> {
    let mut statements = prepared.statements;
    if let [_] = statements.as_slice()
        && let Some(single) = statements.pop()
    {
        return import::commit(db, config_dir, single, now, source).map(|(written, _)| written);
    }
    let mut copied = Vec::new();
    let written = write_all(db, config_dir, &statements, &mut copied, now, source);
    if written.is_err() {
        for path in copied {
            let _ = std::fs::remove_file(path);
        }
    }
    written
}

fn write_all(
    db: &Db,
    config_dir: &Path,
    statements: &[Pending],
    copied: &mut Vec<PathBuf>,
    now: i64,
    source: Source,
) -> AppResult<Written> {
    let mut inputs = DecisionInputs::read(db)?;
    let mut changes = Vec::new();
    for pending in statements {
        copied.extend(import::copy_file(config_dir, pending)?);
        changes.extend(import::statement_changes(pending, &mut inputs, now)?.1);
    }
    let n = statements.len();
    let label = tr!("Import {n} Statements", "{n} Kontoauszüge importieren");
    db.write(Op::new(label, changes), source)
}
