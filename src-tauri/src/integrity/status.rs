//! Settings → Status: a health check computed on this Mac. Statement chains and balances, the last file check,
//! the journal against the database, the inbox, and the rules files.

use std::path::Path;

use chrono::NaiveDate;
use serde::Serialize;
use ts_rs::TS;

use super::FileCheck;
use crate::date::{self, DateOrder};
use crate::db::Db;
use crate::db::journal;
use crate::documents::store as documents;
use crate::error::AppResult;
use crate::statements::store as statements;
use crate::statements::view::{self as statement_view, AccountCoverage};
use crate::taxrules;
use crate::{tr, tr_plural};

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct StatusRow {
    pub label: String,
    pub detail: String,
    /// `OK`, `Gap`, `41 of 41`.
    pub value: String,
    pub tone: Tone,
    /// What a click copies when it isn't the value itself, e.g. a file's full path.
    pub copy_text: Option<String>,
}

/// How a value reads: only ok, warning and error carry an icon; info is a plain fact.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum Tone {
    Ok,
    Warning,
    Error,
    Info,
}

impl Tone {
    fn ok_or(good: bool, otherwise: Tone) -> Tone {
        if good { Tone::Ok } else { otherwise }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct StatusGroup {
    /// Stable across languages: the page anchors the group by it (`status-<id>`).
    pub id: String,
    pub title: String,
    pub rows: Vec<StatusRow>,
}

fn row(
    label: impl Into<String>,
    detail: impl Into<String>,
    value: impl Into<String>,
    tone: Tone,
) -> StatusRow {
    StatusRow {
        label: label.into(),
        detail: detail.into(),
        value: value.into(),
        tone,
        copy_text: None,
    }
}

impl StatusRow {
    fn copying(self, text: impl Into<String>) -> StatusRow {
        StatusRow {
            copy_text: Some(text.into()),
            ..self
        }
    }
}

/// `13 Nov` for a time in milliseconds, in the local timezone.
pub(crate) fn local_day(ms: i64, order: DateOrder) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|t| date::day_month(t.with_timezone(&chrono::Local).date_naive(), order))
        .unwrap_or_default()
}

fn statement_row(db: &Db, account: &AccountCoverage, order: DateOrder) -> AppResult<StatusRow> {
    let until = db
        .read(|c| statements::statements_of(c, &account.id))?
        .iter()
        .filter_map(|s| date::parse(&s.to_date))
        .max()
        .map(|d| {
            let day = date::day_month(d, order);
            tr!("until {day}", "bis {day}")
        });
    let name = account.name.clone();
    Ok(match (until, &account.note) {
        (None, _) => row(
            name,
            tr!(
                "No statement imported yet",
                "Noch kein Kontoauszug importiert"
            ),
            tr!("None", "Keiner"),
            Tone::Info,
        ),
        // The chain's note names its first break: a missing number or balances that don't connect.
        (Some(until), Some(note)) => row(
            name,
            format!("{note} · {until}"),
            tr!("Gap", "Lücke"),
            Tone::Error,
        ),
        (Some(until), None) => row(
            name,
            tr!(
                "Chain complete · balances check out · {until}",
                "Kette vollständig · Salden stimmen · {until}"
            ),
            "OK",
            Tone::Ok,
        ),
    })
}

fn statement_rows(db: &Db, today: NaiveDate, order: DateOrder) -> AppResult<Vec<StatusRow>> {
    // The rows show the chain only, never how far behind an account is.
    statement_view::coverage(db, today, "", order, u32::MAX)?
        .accounts
        .iter()
        .map(|account| statement_row(db, account, order))
        .collect()
}

fn journal_row(db: &Db, config_dir: &Path) -> AppResult<StatusRow> {
    let path = config_dir.join(journal::FILE_NAME);
    let mirror = db.read(|c| journal::compare(c, &path))?;
    let checked = if let Some(first) = mirror.edited.first() {
        let file = journal::FILE_NAME;
        let count = mirror.edited.len();
        row(
            "Journal",
            tr!(
                "{file} · {count} entries differ from the database, the first is entry {first}",
                "{file} · {count} Einträge weichen von der Datenbank ab, der erste ist Eintrag {first}"
            ),
            tr!("Edited", "Bearbeitet"),
            Tone::Error,
        )
    } else if mirror.behind() > 0 {
        let (file, matching, rows) = (journal::FILE_NAME, mirror.matching, mirror.rows);
        row(
            "Journal",
            tr!(
                "{file} · {matching} entries, the database has {rows}; caught up at the next write",
                "{file} · {matching} Einträge, die Datenbank hat {rows}; wird beim nächsten Schreiben nachgeholt"
            ),
            tr!("Behind", "Im Rückstand"),
            Tone::Warning,
        )
    } else {
        let (file, rows) = (journal::FILE_NAME, mirror.rows);
        row(
            "Journal",
            tr!(
                "{file} · {rows} entries · matches the database",
                "{file} · {rows} Einträge · stimmt mit der Datenbank überein"
            ),
            "OK",
            Tone::Ok,
        )
    };
    Ok(checked.copying(path.display().to_string()))
}

fn checksum_row(check: Option<&FileCheck>, order: DateOrder) -> StatusRow {
    match check {
        Some(check) => {
            let good = check.checked as usize - check.problems.len();
            let (day, checked) = (local_day(check.at, order), check.checked);
            row(
                tr!("PDF checksums", "PDF-Prüfsummen"),
                tr!("Last verified {day}", "Zuletzt geprüft am {day}"),
                tr!("{good} of {checked}", "{good} von {checked}"),
                Tone::ok_or(check.problems.is_empty(), Tone::Error),
            )
        }
        None => row(
            tr!("PDF checksums", "PDF-Prüfsummen"),
            tr!("Not verified since launch", "Seit dem Start nicht geprüft"),
            tr!("Not run", "Nicht gelaufen"),
            Tone::Info,
        ),
    }
}

fn inbox_row(db: &Db) -> AppResult<StatusRow> {
    let inbox = db
        .read(documents::documents)?
        .iter()
        .filter(|d| d.pay_date.is_none() && d.state != documents::DocState::Excluded)
        .count();
    let files = tr_plural!(
        inbox,
        "1 file",
        "{inbox} files",
        "1 Datei",
        "{inbox} Dateien"
    );
    Ok(row(
        tr!("Inbox", "Eingang"),
        tr!(
            "docs/inbox/ · documents without a payment date",
            "docs/inbox/ · Belege ohne Zahlungsdatum"
        ),
        files,
        Tone::ok_or(inbox == 0, Tone::Info),
    ))
}

fn file_rows(
    db: &Db,
    config_dir: &Path,
    check: Option<&FileCheck>,
    order: DateOrder,
) -> AppResult<Vec<StatusRow>> {
    Ok(vec![
        checksum_row(check, order),
        journal_row(db, config_dir)?,
        inbox_row(db)?,
    ])
}

fn rules_rows(db: &Db) -> AppResult<Vec<StatusRow>> {
    let overview = taxrules::overview(db)?;
    let mut rows: Vec<StatusRow> = overview
        .years
        .iter()
        .map(|y| {
            let name = tr!("Tax rules {}", "Steuerregeln {}", y.year);
            if y.problems.is_empty() {
                row(&name, y.ruleset.clone(), "OK", Tone::Ok)
            } else {
                row(
                    &name,
                    tr!(
                        "Built-in {} can't be taken on: {}",
                        "Eingebaute {} lassen sich nicht übernehmen: {}",
                        y.builtin_newer.clone().unwrap_or_default(),
                        y.problems.join(" · ")
                    ),
                    tr!("Kept", "Beibehalten"),
                    Tone::Warning,
                )
            }
        })
        .collect();
    let unverified: u32 = overview.years.iter().map(|y| y.unverified).sum();
    rows.push(row(
        tr!("Unverified values", "Ungeprüfte Werte"),
        tr!(
            "Marked \"verified\": false in the rules",
            "In den Regeln mit \"verified\": false markiert"
        ),
        unverified.to_string(),
        Tone::ok_or(unverified == 0, Tone::Warning),
    ));
    Ok(rows)
}

pub fn status(
    db: &Db,
    config_dir: &Path,
    check: Option<&FileCheck>,
    today: NaiveDate,
    order: DateOrder,
) -> AppResult<Vec<StatusGroup>> {
    Ok(vec![
        StatusGroup {
            id: "statements".into(),
            title: tr!("Statements", "Kontoauszüge"),
            rows: statement_rows(db, today, order)?,
        },
        StatusGroup {
            id: "files".into(),
            title: tr!("Files", "Dateien"),
            rows: file_rows(db, config_dir, check, order)?,
        },
        StatusGroup {
            id: "rules".into(),
            title: tr!("Rules", "Regeln"),
            rows: rules_rows(db)?,
        },
    ])
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::db::{Change, Op, Source};
    use crate::documents::store::{DOCUMENTS, DocState, DocumentRow};
    use crate::integrity::{FileProblem, FileTrouble};
    use crate::statements::import;
    use crate::statements::import_tests::open_with_accounts_and_year;
    use crate::taxyears::{self, RulesSource, TaxYearRow};
    use crate::test_support::rules::{minimal_rules, minimal_text, rules_text, set};
    use crate::test_support::statements::{Statement, demo_month};
    use crate::test_support::temp_config_dir;

    const ORDER: DateOrder = DateOrder::DayFirst;
    const NOW: i64 = 1_700_000_000_000;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 13).unwrap()
    }

    fn label(ms: i64) -> String {
        let day = chrono::DateTime::from_timestamp_millis(ms)
            .unwrap()
            .with_timezone(&chrono::Local)
            .date_naive();
        date::day_month(day, ORDER)
    }

    fn import_all(db: &Db, dir: &Path, statements: &[Statement]) {
        for statement in statements {
            let pending = import::prepare(db, dir, statement.pdf()).unwrap();
            import::commit(db, dir, pending, NOW, Source::Import).unwrap();
        }
    }

    fn groups(db: &Db, dir: &Path, check: Option<&FileCheck>) -> Vec<StatusGroup> {
        status(db, dir, check, today(), ORDER).unwrap()
    }

    fn rows_of(groups: &[StatusGroup], title: &str) -> Vec<StatusRow> {
        groups
            .iter()
            .find(|g| g.title == title)
            .unwrap_or_else(|| panic!("no group {title}"))
            .rows
            .clone()
    }

    fn row_of(groups: &[StatusGroup], title: &str, label: &str) -> StatusRow {
        rows_of(groups, title)
            .into_iter()
            .find(|r| r.label == label)
            .unwrap_or_else(|| panic!("no row {label}"))
    }

    fn clean_check() -> FileCheck {
        FileCheck {
            checked: 2,
            problems: vec![],
            at: NOW,
        }
    }

    fn add_document(db: &Db, id: &str, pay_date: Option<&str>, state: DocState) {
        insert_document(db, &document_row(id, pay_date, state));
    }

    fn document_row(id: &str, pay_date: Option<&str>, state: DocState) -> DocumentRow {
        DocumentRow {
            id: id.into(),
            state,
            file: format!("docs/inbox/{id}.pdf"),
            original_name: format!("{id}.pdf"),
            file_hash: crate::statements::file_hash(id.as_bytes()),
            vendor_id: None,
            pay_date: pay_date.map(String::from),
            paid_cents: None,
            item_key: None,
            work_share: 100,
            note: String::new(),
            invoice_cents: None,
            invoice_currency: None,
            invoice_number: None,
            invoice_date: None,
            created_at: 1,
            finished_at: None,
            excluded_at: None,
            exclude_reason: None,
            useful_life: None,
        }
    }

    fn insert_document(db: &Db, row: &DocumentRow) {
        db.write(
            Op::new(
                "Add document",
                vec![Change::insert(DOCUMENTS, row).unwrap()],
            ),
            Source::Seed,
        )
        .unwrap();
    }

    fn journal_entries(db: &Db) -> i64 {
        db.read(|c| Ok(c.query_row("SELECT COUNT(*) FROM journal", [], |r| r.get(0))?))
            .unwrap()
    }

    fn rules_db() -> (tempfile::TempDir, Db) {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        (dir, db)
    }

    fn open_year(db: &Db, year: i32, text: &str) {
        add_year(
            db,
            TaxYearRow::new(year, format!("{year} v1"), text.into(), 1),
        );
    }

    fn add_year(db: &Db, row: TaxYearRow) {
        db.write(
            Op::new(
                "Add year",
                vec![Change::insert(taxyears::TABLE, &row).unwrap()],
            ),
            Source::App,
        )
        .unwrap();
    }

    fn unverified_row(count: u32) -> StatusRow {
        row(
            "Unverified values",
            "Marked \"verified\": false in the rules",
            count.to_string(),
            if count == 0 { Tone::Ok } else { Tone::Warning },
        )
    }

    #[test]
    fn the_groups_come_in_the_order_statements_files_rules() {
        let (dir, db) = open_with_accounts_and_year();

        let titles: Vec<String> = groups(&db, dir.path(), None)
            .into_iter()
            .map(|g| g.title)
            .collect();

        assert_eq!(titles, ["Statements", "Files", "Rules"]);
    }

    #[test]
    fn group_ids_are_the_same_in_every_language_while_titles_follow_it() {
        use crate::i18n::with_lang;
        use crate::settings::Language;
        let (dir, db) = open_with_accounts_and_year();

        let english = with_lang(Language::En, || groups(&db, dir.path(), None));
        let german = with_lang(Language::De, || groups(&db, dir.path(), None));

        let ids = |all: &[StatusGroup]| all.iter().map(|g| g.id.clone()).collect::<Vec<_>>();
        let titles = |all: &[StatusGroup]| all.iter().map(|g| g.title.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&english), ["statements", "files", "rules"]);
        assert_eq!(ids(&german), ids(&english));
        assert_eq!(titles(&german), ["Kontoauszüge", "Dateien", "Regeln"]);
    }

    #[test]
    fn rows_read_in_german_when_the_language_is_german() {
        use crate::i18n::with_lang;
        use crate::settings::Language;
        let (dir, db) = open_with_accounts_and_year();

        let all = with_lang(Language::De, || groups(&db, dir.path(), None));

        assert_eq!(
            row_of(&all, "Kontoauszüge", "Private"),
            row(
                "Private",
                "Noch kein Kontoauszug importiert",
                "Keiner",
                Tone::Info
            )
        );
        assert_eq!(
            row_of(&all, "Dateien", "PDF-Prüfsummen"),
            row(
                "PDF-Prüfsummen",
                "Seit dem Start nicht geprüft",
                "Nicht gelaufen",
                Tone::Info
            )
        );
        assert_eq!(row_of(&all, "Dateien", "Eingang").value, "0 Dateien");
    }

    #[test]
    fn a_complete_chain_with_matching_balances_is_ok() {
        let (dir, db) = open_with_accounts_and_year();
        let first = demo_month(1, 2026, 9, 100_000);
        let second = demo_month(2, 2026, 10, first.new_balance());
        import_all(&db, dir.path(), &[first, second]);

        assert_eq!(
            row_of(&groups(&db, dir.path(), None), "Statements", "Private"),
            row(
                "Private",
                "Chain complete · balances check out · until 21 Oct",
                "OK",
                Tone::Ok
            )
        );
    }

    #[test]
    fn a_numbering_gap_shows_the_coverage_note_and_one_gap() {
        let (dir, db) = open_with_accounts_and_year();
        let first = demo_month(1, 2026, 8, 100_000);
        let third = demo_month(3, 2026, 10, first.new_balance());
        import_all(&db, dir.path(), &[first, third]);

        assert_eq!(
            row_of(&groups(&db, dir.path(), None), "Statements", "Private"),
            row(
                "Private",
                "Statement Nr. 002/2026 was never imported: no lines between 21 Aug and 1 Oct. · until 21 Oct",
                "Gap",
                Tone::Error
            )
        );
    }

    #[test]
    fn balances_that_do_not_connect_are_reported_as_a_gap_with_the_two_statements() {
        let (dir, db) = open_with_accounts_and_year();
        let first = demo_month(1, 2026, 9, 100_000);
        let second = demo_month(2, 2026, 10, first.new_balance() + 100);
        import_all(&db, dir.path(), &[first, second]);

        assert_eq!(
            row_of(&groups(&db, dir.path(), None), "Statements", "Private"),
            row(
                "Private",
                "The balances of Nr. 001/2026 and Nr. 002/2026 don't connect. · until 21 Oct",
                "Gap",
                Tone::Error
            )
        );
    }

    #[test]
    fn an_account_without_statements_says_none_imported() {
        let (dir, db) = open_with_accounts_and_year();

        assert_eq!(
            rows_of(&groups(&db, dir.path(), None), "Statements"),
            ["Private", "Household", "Business"].map(|name| row(
                name,
                "No statement imported yet",
                "None",
                Tone::Info
            ))
        );
    }

    #[test]
    fn without_a_check_the_checksums_are_not_run() {
        let (dir, db) = open_with_accounts_and_year();

        assert_eq!(
            row_of(&groups(&db, dir.path(), None), "Files", "PDF checksums"),
            row(
                "PDF checksums",
                "Not verified since launch",
                "Not run",
                Tone::Info
            )
        );
    }

    #[test]
    fn a_clean_check_reports_every_file_good_and_the_day_it_ran() {
        let (dir, db) = open_with_accounts_and_year();

        assert_eq!(
            row_of(
                &groups(&db, dir.path(), Some(&clean_check())),
                "Files",
                "PDF checksums"
            ),
            row(
                "PDF checksums",
                format!("Last verified {}", label(NOW)),
                "2 of 2",
                Tone::Ok
            )
        );
    }

    #[test]
    fn a_check_with_problems_counts_only_the_good_files_and_is_not_ok() {
        let (dir, db) = open_with_accounts_and_year();
        let check = FileCheck {
            checked: 4,
            problems: vec![FileProblem {
                trouble: FileTrouble::Missing,
                file: "docs/2026/2026-11-10-invoice-a.pdf".into(),
                what: "Document · invoice-a".into(),
            }],
            at: NOW,
        };

        assert_eq!(
            row_of(
                &groups(&db, dir.path(), Some(&check)),
                "Files",
                "PDF checksums"
            ),
            row(
                "PDF checksums",
                format!("Last verified {}", label(NOW)),
                "3 of 4",
                Tone::Error
            )
        );
    }

    #[test]
    fn a_journal_file_with_as_many_lines_as_the_database_rows_is_ok() {
        let (dir, db) = open_with_accounts_and_year();
        let journal_path = dir.path().join(journal::FILE_NAME);
        let mut text = std::fs::read_to_string(&journal_path).unwrap();
        text.push_str("\n   \n\n");
        std::fs::write(&journal_path, text).unwrap();

        assert_eq!(
            row_of(&groups(&db, dir.path(), None), "Files", "Journal"),
            row(
                "Journal",
                format!(
                    "journal.jsonl · {} entries · matches the database",
                    journal_entries(&db)
                ),
                "OK",
                Tone::Ok
            )
            .copying(dir.path().join("journal.jsonl").display().to_string())
        );
    }

    #[test]
    fn a_journal_file_that_lost_lines_is_behind() {
        let (dir, db) = open_with_accounts_and_year();
        std::fs::write(dir.path().join(journal::FILE_NAME), "").unwrap();

        assert_eq!(
            row_of(&groups(&db, dir.path(), None), "Files", "Journal"),
            row(
                "Journal",
                format!(
                    "journal.jsonl · 0 entries, the database has {}; caught up at the next write",
                    journal_entries(&db)
                ),
                "Behind",
                Tone::Warning
            )
            .copying(dir.path().join("journal.jsonl").display().to_string())
        );
    }

    #[test]
    fn a_journal_file_with_changed_lines_is_edited_and_names_the_first_entry() {
        let (dir, db) = open_with_accounts_and_year();
        let journal_path = dir.path().join(journal::FILE_NAME);
        let text = std::fs::read_to_string(&journal_path).unwrap();
        let mut lines: Vec<String> = text.lines().map(String::from).collect();
        let first_seq = serde_json::from_str::<journal::Entry>(&lines[0])
            .unwrap()
            .seq;
        for line in &mut lines[..2] {
            *line = line.replacen("\"label\":\"", "\"label\":\"Edited ", 1);
        }
        std::fs::write(&journal_path, format!("{}\n", lines.join("\n"))).unwrap();

        assert_eq!(
            row_of(&groups(&db, dir.path(), None), "Files", "Journal"),
            row(
                "Journal",
                format!(
                    "journal.jsonl · 2 entries differ from the database, the first is entry {first_seq}"
                ),
                "Edited",
                Tone::Error
            )
            .copying(journal_path.display().to_string())
        );
    }

    #[test]
    fn a_journal_file_missing_a_line_in_the_middle_is_edited() {
        let (dir, db) = open_with_accounts_and_year();
        let journal_path = dir.path().join(journal::FILE_NAME);
        let text = std::fs::read_to_string(&journal_path).unwrap();
        let mut lines: Vec<&str> = text.lines().collect();
        let removed = serde_json::from_str::<journal::Entry>(lines.remove(1))
            .unwrap()
            .seq;
        std::fs::write(&journal_path, format!("{}\n", lines.join("\n"))).unwrap();

        assert_eq!(
            row_of(&groups(&db, dir.path(), None), "Files", "Journal"),
            row(
                "Journal",
                format!(
                    "journal.jsonl · 1 entries differ from the database, the first is entry {removed}"
                ),
                "Edited",
                Tone::Error
            )
            .copying(journal_path.display().to_string())
        );
    }

    #[test]
    fn the_inbox_counts_documents_without_a_payment_date_that_are_not_excluded() {
        let (dir, db) = open_with_accounts_and_year();
        let inbox = |label: &str| {
            row(
                "Inbox",
                "docs/inbox/ · documents without a payment date",
                label,
                if label == "0 files" {
                    Tone::Ok
                } else {
                    Tone::Info
                },
            )
        };
        assert_eq!(
            row_of(&groups(&db, dir.path(), None), "Files", "Inbox"),
            inbox("0 files")
        );

        add_document(&db, "doc-a", None, DocState::Draft);
        add_document(&db, "doc-dated", Some("2026-11-10"), DocState::Draft);
        add_document(&db, "doc-out", None, DocState::Excluded);
        assert_eq!(
            row_of(&groups(&db, dir.path(), None), "Files", "Inbox"),
            inbox("1 file")
        );

        add_document(&db, "doc-b", None, DocState::Draft);
        assert_eq!(
            row_of(&groups(&db, dir.path(), None), "Files", "Inbox"),
            inbox("2 files")
        );
    }

    #[test]
    fn without_tax_years_only_the_unverified_count_remains() {
        let (dir, db) = rules_db();

        assert_eq!(
            rows_of(&groups(&db, dir.path(), None), "Rules"),
            [unverified_row(0)]
        );
    }

    #[test]
    fn every_tax_year_is_listed_newest_first_with_its_ruleset() {
        let (dir, db) = rules_db();
        open_year(&db, 2025, &minimal_text(2025));
        open_year(&db, 2026, &minimal_text(2026));

        assert_eq!(
            rows_of(&groups(&db, dir.path(), None), "Rules"),
            [
                row("Tax rules 2026", "2026 v1", "OK", Tone::Ok),
                row("Tax rules 2025", "2025 v1", "OK", Tone::Ok),
                unverified_row(0)
            ]
        );
    }

    #[test]
    fn a_year_with_the_owners_version_is_listed_as_ok() {
        let (dir, db) = rules_db();
        add_year(
            &db,
            TaxYearRow {
                rules_source: RulesSource::Own,
                ..TaxYearRow::new(2026, "2026 v4 (own)".into(), minimal_text(2026), 1)
            },
        );

        assert_eq!(
            rows_of(&groups(&db, dir.path(), None), "Rules")[0],
            row("Tax rules 2026", "2026 v4 (own)", "OK", Tone::Ok)
        );
    }

    #[test]
    fn a_built_in_version_that_recorded_data_rules_out_is_kept_out_with_a_warning() {
        let (dir, db) = rules_db();
        open_year(&db, 2026, &minimal_text(2026));
        insert_document(
            &db,
            &DocumentRow {
                item_key: Some("books".into()),
                ..document_row("doc-books", Some("2026-03-03"), DocState::Draft)
            },
        );

        assert_eq!(
            rows_of(&groups(&db, dir.path(), None), "Rules")[0],
            row(
                "Tax rules 2026",
                &format!(
                    "Built-in {} can't be taken on: items: \"books\" is missing, but entries use it; keys can't be removed or renamed",
                    crate::taxrules::check::read(
                        crate::taxrules::files::bundled(2026).unwrap(),
                        &Default::default()
                    )
                    .unwrap()
                    .ruleset
                ),
                "Kept",
                Tone::Warning
            )
        );
    }

    #[test]
    fn a_row_serializes_with_a_lower_case_tone_and_a_camel_case_copy_text() {
        let plain = row("Inbox", "detail", "0 files", Tone::Ok);
        let copying = row("Journal", "detail", "OK", Tone::Info).copying("/data/journal.jsonl");

        assert_eq!(
            serde_json::to_value(&plain).unwrap(),
            json!({
                "label": "Inbox",
                "detail": "detail",
                "value": "0 files",
                "tone": "ok",
                "copyText": null
            })
        );
        assert_eq!(
            serde_json::to_value(&copying).unwrap(),
            json!({
                "label": "Journal",
                "detail": "detail",
                "value": "OK",
                "tone": "info",
                "copyText": "/data/journal.jsonl"
            })
        );
    }

    #[test]
    fn tones_serialize_as_lower_case_words() {
        for (tone, expected) in [
            (Tone::Ok, "ok"),
            (Tone::Warning, "warning"),
            (Tone::Error, "error"),
            (Tone::Info, "info"),
        ] {
            assert_eq!(serde_json::to_value(tone).unwrap(), json!(expected));
        }
    }

    #[test]
    fn only_the_journal_row_offers_text_to_copy() {
        let (dir, db) = open_with_accounts_and_year();
        let all = groups(&db, dir.path(), None);

        let copying: Vec<String> = all
            .iter()
            .flat_map(|g| g.rows.iter())
            .filter(|r| r.copy_text.is_some())
            .map(|r| r.label.clone())
            .collect();

        assert_eq!(copying, ["Journal"]);
    }

    #[test]
    fn unverified_values_are_summed_over_all_years() {
        let (dir, db) = rules_db();
        for year in [2026, 2027] {
            let mut rules = minimal_rules(year);
            set(&mut rules, "/items/0/verified", json!(false));
            open_year(&db, year, &rules_text(&rules));
        }

        assert_eq!(
            row_of(&groups(&db, dir.path(), None), "Rules", "Unverified values"),
            unverified_row(2)
        );
    }
}
