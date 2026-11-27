use std::collections::HashMap;
use std::path::Path;

use super::import::{self, ChainKind, ImportPreview, ImportQueue, Pending, slug};
use super::store::{self, StatementRow, TransactionRow};
use crate::accounts::{self, AccountRow};
use crate::date::DateOrder;
use crate::db::{Change, Db, Op, Source};
use crate::error::{AppError, AppResult};
use crate::platform::pdf::write::{self, Font, Run};
use crate::rules::store::{Action, DecisionRow};
use crate::settings::NumberFormat;
use crate::taxyears::YearState;
use crate::test_support::demo::DEMO_ACCOUNTS;
use crate::test_support::statements::{Statement, StatementLine, demo_month};
use crate::test_support::subscriptions::{add as add_subscription, form as subscription_form};
use crate::test_support::temp_config_dir;

const NOW: i64 = 1_700_000_000;

/// A database holding the demo accounts as `account-1` (Private), `account-2` and `account-3`.
pub(crate) fn open_with_accounts() -> (tempfile::TempDir, Db) {
    let dir = temp_config_dir();
    let db = Db::open(dir.path()).unwrap();
    let changes = DEMO_ACCOUNTS
        .iter()
        .enumerate()
        .map(|(i, (name, iban))| {
            Change::insert(
                accounts::TABLE,
                &AccountRow {
                    id: format!("account-{}", i + 1),
                    name: (*name).into(),
                    bank: "Example Sparkasse".into(),
                    iban: (*iban).into(),
                    own: true,
                    created_at: i as i64,
                    statement_name: None,
                    opened_on: None,
                    closed_on: None,
                },
            )
        })
        .collect::<AppResult<Vec<_>>>()
        .unwrap();
    db.write(Op::new("Add accounts", changes), Source::Seed)
        .unwrap();
    (dir, db)
}

/// `open_with_accounts` plus an open 2026 tax year whose only item is `books` (KZ 720).
pub(crate) fn open_with_accounts_and_year() -> (tempfile::TempDir, Db) {
    use crate::taxyears::{self, TaxYearRow, YearState};
    let (dir, db) = open_with_accounts();
    let row = TaxYearRow {
        state: YearState::Open,
        closed_at: None,
        ..TaxYearRow::new(
            2026,
            "2026 v1".into(),
            crate::test_support::rules::minimal_text(2026),
            1,
        )
    };
    db.write(
        Op::new(
            "Add year",
            vec![Change::insert(taxyears::TABLE, &row).unwrap()],
        ),
        Source::App,
    )
    .unwrap();
    (dir, db)
}

pub(crate) fn october() -> Statement {
    demo_month(10, 2026, 10, 141_230)
}

/// Inserts the tax year with `state`, or changes its state when it exists; written as the app does.
pub(crate) fn set_year_state(db: &Db, year: i32, state: crate::taxyears::YearState) {
    use crate::taxyears::{self, TaxYearRow, YearState};
    let closed_at = (state == YearState::Closed).then_some(2);
    let change = match db.read(|c| taxyears::row(c, year)).unwrap() {
        Some(before) => {
            let after = TaxYearRow {
                state,
                closed_at,
                ..before.clone()
            };
            Change::update(taxyears::TABLE, &before, &after).unwrap()
        }
        None => {
            let row = TaxYearRow {
                state,
                closed_at,
                ..TaxYearRow::new(
                    year,
                    format!("{year} v1"),
                    crate::test_support::rules::minimal_text(year),
                    1,
                )
            };
            Change::insert(taxyears::TABLE, &row).unwrap()
        }
    };
    db.write(Op::new("Set year state", vec![change]), Source::App)
        .unwrap();
}

/// January 2026 with one more card payment to STREAMFLIX dated 30 December 2025, so it spans two tax years:
/// 8 lines, the E-COMM ones on 2025-12-30, 2026-01-07 and 2026-01-10.
pub(crate) fn two_year_statement() -> Statement {
    let mut statement = demo_month(1, 2026, 1, 141_230);
    let december = chrono::NaiveDate::from_ymd_opt(2025, 12, 30).unwrap();
    statement.lines.insert(
        0,
        StatementLine {
            text: format!("E-COMM {:>8} AT  K1   28.12. 00:00", "9,99"),
            extra: vec!["STREAMFLIX WIEN 1010 040".into()],
            value_date: december,
            cents: -999,
        },
    );
    statement.from = december;
    statement
}

fn prepared(db: &Db, dir: &Path, statement: &Statement) -> Pending {
    import::prepare(db, dir, statement.pdf()).unwrap()
}

fn imported(db: &Db, dir: &Path, statement: &Statement) -> StatementRow {
    let pending = prepared(db, dir, statement);
    import::commit(db, dir, pending, NOW, Source::Import)
        .unwrap()
        .1
}

fn refusal(result: AppResult<Pending>) -> String {
    match result {
        Err(AppError::InvalidInput(message)) => message,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn lines_of(db: &Db, statement_id: &str) -> Vec<TransactionRow> {
    db.read(|c| store::transactions_of(c, statement_id))
        .unwrap()
}

fn count(db: &Db, table: &str) -> i64 {
    db.read(|c| Ok(c.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?))
        .unwrap()
}

fn preview_of(db: &Db, pending: &Pending) -> ImportPreview {
    import::preview(
        db,
        "token-1".into(),
        "october.pdf".into(),
        pending,
        NumberFormat::DotDecimal,
        DateOrder::DayFirst,
    )
    .unwrap()
}

fn household_transfer() -> StatementLine {
    StatementLine {
        text: "Dauerauftrag".into(),
        extra: vec![
            "HOUSEHOLD".into(),
            "AT94 1999 9000 0000 0002".into(),
            "HAUSHALT".into(),
        ],
        value_date: chrono::NaiveDate::from_ymd_opt(2026, 10, 2).unwrap(),
        cents: -50_000,
    }
}

#[test]
fn a_name_becomes_a_lower_case_file_slug() {
    for (name, expected) in [
        ("Private", "private"),
        ("Haushalt Ötzi", "haushalt-oetzi"),
        ("Große Brücke", "grosse-bruecke"),
        ("  ", "account"),
        ("", "account"),
        ("---", "account"),
        ("Savings -- (2026)!", "savings-2026"),
        ("  Business  ", "business"),
    ] {
        assert_eq!(slug(name), expected, "{name:?}");
    }
}

#[test]
fn a_demo_statement_is_prepared_for_the_account_with_its_iban() {
    let (dir, db) = open_with_accounts();
    let statement = october();
    let bytes = statement.pdf();

    let pending = import::prepare(&db, dir.path(), bytes.clone()).unwrap();

    assert_eq!(pending.account.id, "account-1");
    assert_eq!(pending.account.name, "Private");
    assert_eq!(pending.hash, super::file_hash(&bytes));
    assert_eq!(pending.bytes, bytes);
    assert_eq!(pending.pages, 1);
    assert_eq!(pending.parsed.number, 10);
    assert_eq!(pending.parsed.year, 2026);
    assert_eq!(pending.parsed.lines.len(), 7);
    assert_eq!(pending.file, "statements/2026/private-010.pdf");
    assert!(!dir.path().join("statements").exists());
}

#[test]
fn a_statement_goes_to_the_account_whose_iban_it_prints() {
    let (dir, db) = open_with_accounts();
    let mut statement = demo_month(3, 2026, 3, 141_230);
    statement.iban = "AT94 1999 9000 0000 0002".into();

    let pending = prepared(&db, dir.path(), &statement);

    assert_eq!(pending.account.id, "account-2");
    assert_eq!(pending.file, "statements/2026/household-003.pdf");
}

#[test]
fn bytes_that_are_not_a_pdf_are_refused() {
    let (dir, db) = open_with_accounts();
    let message = refusal(import::prepare(&db, dir.path(), b"just some text".to_vec()));
    assert_eq!(message, "The data isn't a readable PDF");
}

#[test]
fn a_pdf_that_is_not_a_statement_is_refused() {
    let (dir, db) = open_with_accounts();
    let page = vec![Run {
        x: 50.0,
        y: 700.0,
        size: 12.0,
        font: Font::Helvetica,
        text: "Shopping list: bread, milk".into(),
    }];
    let message = refusal(import::prepare(&db, dir.path(), write::write(&[page])));
    assert!(
        message.starts_with("This isn't a statement Hamster can read"),
        "{message}"
    );
}

#[test]
fn a_tampered_statement_is_refused() {
    let (dir, db) = open_with_accounts();
    let message = refusal(import::prepare(
        &db,
        dir.path(),
        october().tampered_pdf(1, -90_000),
    ));
    assert!(
        message.starts_with("The statement doesn't add up."),
        "{message}"
    );
    assert_eq!(count(&db, "statements"), 0);
}

#[test]
fn a_statement_of_an_unknown_iban_names_settings_and_masks_the_iban() {
    let (dir, db) = open_with_accounts();
    let mut statement = october();
    statement.iban = "AT61 1904 3002 3457 3201".into();

    let message = refusal(import::prepare(&db, dir.path(), statement.pdf()));

    assert_eq!(
        message,
        "No account has the IBAN AT•• •••• 3201; add it in Settings → Accounts first"
    );
}

#[test]
fn the_same_file_again_is_refused_with_the_number_it_was_imported_as() {
    let (dir, db) = open_with_accounts();
    imported(&db, dir.path(), &october());

    let message = refusal(import::prepare(&db, dir.path(), october().pdf()));

    assert_eq!(message, "This file was already imported as Nr. 010/2026");
}

#[test]
fn another_file_with_the_same_account_and_number_is_refused() {
    let (dir, db) = open_with_accounts();
    imported(&db, dir.path(), &october());
    let mut other = october();
    other.lines[1].cents = -90_000;

    let message = refusal(import::prepare(&db, dir.path(), other.pdf()));

    assert_eq!(message, "Nr. 010/2026 of Private is already imported");
}

#[test]
fn the_same_number_of_another_account_is_not_a_duplicate() {
    let (dir, db) = open_with_accounts();
    imported(&db, dir.path(), &october());
    let mut other = october();
    other.iban = "AT94 1999 9000 0000 0002".into();
    other.lines[1].cents = -90_000;

    let pending = prepared(&db, dir.path(), &other);

    assert_eq!(pending.file, "statements/2026/household-010.pdf");
}

#[test]
fn a_taken_file_name_with_different_content_gets_a_numbered_suffix() {
    let (dir, db) = open_with_accounts();
    let folder = dir.path().join("statements/2026");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("private-010.pdf"), b"another file").unwrap();

    assert_eq!(
        prepared(&db, dir.path(), &october()).file,
        "statements/2026/private-010-2.pdf"
    );

    std::fs::write(folder.join("private-010-2.pdf"), b"yet another").unwrap();
    assert_eq!(
        prepared(&db, dir.path(), &october()).file,
        "statements/2026/private-010-3.pdf"
    );
}

#[test]
fn a_leftover_file_with_the_same_content_keeps_its_name() {
    let (dir, db) = open_with_accounts();
    let folder = dir.path().join("statements/2026");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("private-010.pdf"), october().pdf()).unwrap();

    assert_eq!(
        prepared(&db, dir.path(), &october()).file,
        "statements/2026/private-010.pdf"
    );
}

#[test]
fn committing_copies_the_pdf_unchanged_and_stores_the_statement() {
    let (dir, db) = open_with_accounts();
    let statement = october();
    let bytes = statement.pdf();
    let pending = import::prepare(&db, dir.path(), bytes.clone()).unwrap();
    let hash = pending.hash.clone();

    let (written, row) = import::commit(&db, dir.path(), pending, NOW, Source::Import).unwrap();

    assert_eq!(written.label, "Import Statement Nr. 010/2026");
    assert_eq!(
        std::fs::read(dir.path().join("statements/2026/private-010.pdf")).unwrap(),
        bytes
    );
    let expected = StatementRow {
        id: row.id.clone(),
        account_id: "account-1".into(),
        number: 10,
        year: 2026,
        from_date: "2026-10-01".into(),
        to_date: "2026-10-21".into(),
        old_balance: 141_230,
        credits: 285_000,
        debits: -112_688,
        new_balance: 313_542,
        layout: "sparkasse-george-1".into(),
        file_hash: hash,
        file: "statements/2026/private-010.pdf".into(),
        pages: 1,
        imported_at: NOW,
    };
    assert_eq!(row, expected);
    assert_eq!(
        db.read(|c| store::statements_of(c, "account-1")).unwrap(),
        vec![expected]
    );
}

#[test]
fn the_copied_statement_pdf_is_private_and_an_existing_copy_is_kept() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, db) = open_with_accounts();
    let path = dir.path().join("statements/2026/private-010.pdf");
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;

    imported(&db, dir.path(), &october());
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(path.parent().unwrap()), 0o700);
}

#[test]
fn committing_over_a_leftover_file_with_the_same_content_does_not_rewrite_it() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, db) = open_with_accounts();
    let path = dir.path().join("statements/2026/private-010.pdf");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, october().pdf()).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();

    imported(&db, dir.path(), &october());

    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o640);
    assert_eq!(std::fs::read(&path).unwrap(), october().pdf());
}

#[test]
fn committing_over_a_file_with_other_content_fails_and_leaves_that_file_unchanged() {
    let (dir, db) = open_with_accounts();
    let pending = prepared(&db, dir.path(), &october());
    let path = dir.path().join(&pending.file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"saved by another import").unwrap();

    let result = import::commit(&db, dir.path(), pending, NOW, Source::Import);

    assert!(matches!(result, Err(AppError::Io(_))), "{result:?}");
    assert_eq!(std::fs::read(&path).unwrap(), b"saved by another import");
    assert_eq!(count(&db, store::STATEMENTS), 0);
}

#[test]
fn a_file_name_promised_to_an_earlier_statement_with_another_hash_is_skipped() {
    let (dir, db) = open_with_accounts();
    let earlier = prepared(&db, dir.path(), &october());

    let other = import::free_file(
        dir.path(),
        &earlier.account,
        &earlier.parsed,
        "another-hash",
        std::slice::from_ref(&earlier),
    );
    let same = import::free_file(
        dir.path(),
        &earlier.account,
        &earlier.parsed,
        &earlier.hash,
        std::slice::from_ref(&earlier),
    );
    let alone = import::free_file(
        dir.path(),
        &earlier.account,
        &earlier.parsed,
        "another-hash",
        &[],
    );

    assert_eq!(other, "statements/2026/private-010-2.pdf");
    assert_eq!(same, "statements/2026/private-010.pdf");
    assert_eq!(alone, "statements/2026/private-010.pdf");
}

#[test]
fn a_failed_import_removes_the_pdf_it_just_copied() {
    let (dir, db) = open_with_accounts();
    let statement = october();
    let first = prepared(&db, dir.path(), &statement);
    let again = Pending {
        file: "statements/2026/private-010-copy.pdf".into(),
        ..first.clone()
    };
    let copy = dir.path().join(&again.file);
    import::commit(&db, dir.path(), first, NOW, Source::Import).unwrap();

    assert!(import::commit(&db, dir.path(), again, NOW, Source::Import).is_err());

    assert!(!copy.exists());
    assert_eq!(count(&db, store::STATEMENTS), 1);
}

#[test]
fn a_failed_import_keeps_a_pdf_that_was_already_there() {
    let (dir, db) = open_with_accounts();
    let statement = october();
    let first = prepared(&db, dir.path(), &statement);
    let second = first.clone();
    let path = dir.path().join(&first.file);
    import::commit(&db, dir.path(), first, NOW, Source::Import).unwrap();

    assert!(import::commit(&db, dir.path(), second, NOW, Source::Import).is_err());

    assert_eq!(std::fs::read(&path).unwrap(), statement.pdf());
    assert_eq!(count(&db, store::STATEMENTS), 1);
}

#[test]
fn committing_stores_one_transaction_per_line_in_printed_order() {
    let (dir, db) = open_with_accounts();
    let row = imported(&db, dir.path(), &october());

    let lines = lines_of(&db, &row.id);

    let shown: Vec<(&str, i64, &str)> = lines
        .iter()
        .map(|l| (l.text.as_str(), l.cents, l.value_date.as_str()))
        .collect();
    assert_eq!(
        shown,
        vec![
            ("GEHALT 10/2026", 285_000, "2026-10-01"),
            ("Miete 10/2026", -98_000, "2026-10-03"),
            ("POS 58,30 AT K1 04.10. 17:40", -5_830, "2026-10-05"),
            ("E-COMM 12,99 AT K1 06.10. 00:00", -1_299, "2026-10-07"),
            ("E-COMM 24,00 USD K1 08.10. 00:00", -2_248, "2026-10-10"),
            ("RE 2026-0412", -4_690, "2026-10-14"),
            ("POS 6,21 AT K1 20.10. 09:12", -621, "2026-10-21"),
        ]
    );
    for line in &lines {
        assert_eq!(line.statement_id, row.id);
        assert_eq!(line.account_id, "account-1");
        assert_eq!(line.page, 1);
    }
}

#[test]
fn a_transfer_line_keeps_its_counterparty_and_detail_lines() {
    let (dir, db) = open_with_accounts();
    let row = imported(&db, dir.path(), &october());

    let lines = lines_of(&db, &row.id);

    let salary = &lines[0];
    assert_eq!(
        salary.extra,
        r#"["NORDWIND SOFTWARE GMBH","260101000000001","GEHALT 10/2026"]"#
    );
    assert_eq!(
        salary.counterparty.as_deref(),
        Some("NORDWIND SOFTWARE GMBH")
    );
    assert_eq!(salary.counterparty_iban, None);
    assert_eq!(salary.card_kind, None);
    assert_eq!(salary.merchant, None);
}

#[test]
fn card_payments_store_their_kind_date_time_merchant_and_foreign_amount() {
    let (dir, db) = open_with_accounts();
    let row = imported(&db, dir.path(), &october());
    let lines = lines_of(&db, &row.id);
    let by_merchant = |merchant: &str| {
        lines
            .iter()
            .find(|l| l.merchant.as_deref() == Some(merchant))
            .unwrap_or_else(|| panic!("no line of {merchant}"))
    };

    let terminal = by_merchant("TANKSTELLE RHEIN LUSTENAU 6890");
    assert_eq!(terminal.card_kind.as_deref(), Some("terminal"));
    assert_eq!(terminal.card_date.as_deref(), Some("2026-10-04"));
    assert_eq!(terminal.card_time.as_deref(), Some("17:40"));
    assert_eq!(terminal.counterparty, None);
    assert_eq!(
        (terminal.original_cents, &terminal.original_currency),
        (None, &None)
    );
    assert_eq!(
        (terminal.fx_fee, &terminal.fx_rate, &terminal.fx_date),
        (None, &None, &None)
    );

    let online = by_merchant("STREAMFLIX WIEN 1010");
    assert_eq!(online.card_kind.as_deref(), Some("online"));
    assert_eq!(online.card_time, None);

    let foreign = by_merchant("LUMEN AI SAN FRANCISCO");
    assert_eq!(foreign.card_kind.as_deref(), Some("online"));
    assert_eq!(foreign.card_date.as_deref(), Some("2026-10-08"));
    assert_eq!(foreign.original_cents, Some(2_400));
    assert_eq!(foreign.original_currency.as_deref(), Some("USD"));
    assert_eq!(foreign.fx_fee, Some(49));
    assert_eq!(foreign.fx_rate.as_deref(), Some("1,0912"));
    assert_eq!(foreign.fx_date.as_deref(), Some("2026-10-06"));
}

#[test]
fn a_line_to_another_own_account_is_a_transfer_and_others_are_not() {
    let (dir, db) = open_with_accounts();
    let mut statement = october();
    statement.lines.insert(1, household_transfer());

    let row = imported(&db, dir.path(), &statement);

    let lines = lines_of(&db, &row.id);
    let transfers: Vec<Option<&str>> = lines
        .iter()
        .filter(|l| l.transfer)
        .map(|l| l.counterparty.as_deref())
        .collect();
    assert_eq!(transfers, vec![Some("HOUSEHOLD")]);
    assert_eq!(lines.iter().filter(|l| !l.transfer).count(), 7);
}

#[test]
fn a_line_to_an_account_that_is_not_the_owners_is_no_transfer() {
    let (dir, db) = open_with_accounts();
    db.write(
        Op::new(
            "Add account",
            vec![
                Change::insert(
                    accounts::TABLE,
                    &AccountRow {
                        id: "other".into(),
                        name: "Bookshop".into(),
                        bank: "Example Sparkasse".into(),
                        iban: "AT091999900000000077".into(),
                        own: false,
                        created_at: 10,
                        statement_name: None,
                        opened_on: None,
                        closed_on: None,
                    },
                )
                .unwrap(),
            ],
        ),
        Source::Ui,
    )
    .unwrap();

    let row = imported(&db, dir.path(), &october());

    assert!(lines_of(&db, &row.id).iter().all(|l| !l.transfer));
}

#[test]
fn undoing_an_import_removes_its_rows_and_keeps_the_copied_file() {
    let (dir, db) = open_with_accounts();
    imported(&db, dir.path(), &october());
    assert_eq!(count(&db, "statements"), 1);
    assert_eq!(count(&db, "transactions"), 7);

    let undone = db.undo().unwrap().unwrap();

    assert_eq!(undone.label, "Import Statement Nr. 010/2026");
    assert_eq!(count(&db, "statements"), 0);
    assert_eq!(count(&db, "transactions"), 0);
    assert!(dir.path().join("statements/2026/private-010.pdf").exists());
}

#[test]
fn a_statement_can_be_imported_again_after_undo_and_reuses_the_kept_file() {
    let (dir, db) = open_with_accounts();
    imported(&db, dir.path(), &october());
    db.undo().unwrap();

    let pending = prepared(&db, dir.path(), &october());

    assert_eq!(pending.file, "statements/2026/private-010.pdf");
    import::commit(&db, dir.path(), pending, NOW, Source::Import).unwrap();
    assert_eq!(count(&db, "statements"), 1);
}

#[test]
fn the_first_statement_of_an_account_previews_with_its_balance_equation() {
    let (dir, db) = open_with_accounts();
    let pending = prepared(&db, dir.path(), &october());

    let preview = preview_of(&db, &pending);

    assert_eq!(
        preview,
        ImportPreview {
            token: "token-1".into(),
            file_name: "october.pdf".into(),
            summary: "Kontoauszug Nr. 010/2026 · 1 page · 1 Oct – 21 Oct 2026".into(),
            account_name: "Private".into(),
            statements: 1,
            skipped: None,
            lines: 7,
            balance: "1,412.30 + 2,850.00 − 1,126.88 = 3,135.42".into(),
            chain: ChainKind::First,
            chain_title: "The account's first statement".into(),
            chain_detail: "Later statements are checked against it.".into(),
            file: "statements/2026/private-010.pdf".into(),
        }
    );
}

#[test]
fn the_summary_follows_the_date_order_and_the_balance_the_number_format() {
    let (dir, db) = open_with_accounts();
    let pending = prepared(&db, dir.path(), &october());

    let preview = import::preview(
        &db,
        "t".into(),
        "october.pdf".into(),
        &pending,
        NumberFormat::CommaDecimal,
        DateOrder::MonthFirst,
    )
    .unwrap();

    assert_eq!(
        preview.summary,
        "Kontoauszug Nr. 010/2026 · 1 page · Oct 1 – Oct 21, 2026"
    );
    assert_eq!(preview.balance, "1.412,30 + 2.850,00 − 1.126,88 = 3.135,42");
}

#[test]
fn a_statement_that_continues_the_last_one_says_so() {
    let (dir, db) = open_with_accounts();
    let september = demo_month(9, 2026, 9, 141_230);
    imported(&db, dir.path(), &september);
    let october = demo_month(10, 2026, 10, september.new_balance());
    let pending = prepared(&db, dir.path(), &october);

    let preview = preview_of(&db, &pending);

    assert_eq!(preview.chain, ChainKind::Continues);
    assert_eq!(preview.chain_title, "Continues Nr. 009/2026 without a gap");
    assert_eq!(
        preview.chain_detail,
        "Old balance €3,135.42 equals the last new balance."
    );
}

#[test]
fn a_skipped_number_previews_as_a_gap() {
    let (dir, db) = open_with_accounts();
    let august = demo_month(8, 2026, 8, 141_230);
    imported(&db, dir.path(), &august);
    let october = demo_month(10, 2026, 10, august.new_balance());
    let pending = prepared(&db, dir.path(), &october);

    let preview = preview_of(&db, &pending);

    assert_eq!(preview.chain, ChainKind::Gap);
    assert_eq!(
        preview.chain_title,
        "Statements are missing before this one"
    );
    assert_eq!(
        preview.chain_detail,
        "Expected Nr. 009/2026 next; it imports, and the account shows the gap."
    );
}

#[test]
fn balances_that_do_not_connect_preview_as_a_gap() {
    let (dir, db) = open_with_accounts();
    let september = demo_month(9, 2026, 9, 141_230);
    imported(&db, dir.path(), &september);
    let october = demo_month(10, 2026, 10, 100_000);
    let pending = prepared(&db, dir.path(), &october);

    let preview = preview_of(&db, &pending);

    assert_eq!(preview.chain, ChainKind::Gap);
    assert_eq!(
        preview.chain_title,
        "The old balance doesn't continue the last statement"
    );
    assert_eq!(
        preview.chain_detail,
        "The last new balance was +€3,135.42; it imports, and the account shows the gap."
    );
}

#[test]
fn only_the_same_accounts_earlier_statements_count_for_the_chain() {
    let (dir, db) = open_with_accounts();
    let mut household = demo_month(9, 2026, 9, 141_230);
    household.iban = "AT94 1999 9000 0000 0002".into();
    imported(&db, dir.path(), &household);
    let pending = prepared(&db, dir.path(), &october());

    assert_eq!(preview_of(&db, &pending).chain, ChainKind::First);
}

fn store_card_rule(db: &Db) {
    let rule = crate::rules::store::RuleRow {
        contains: crate::rules::encode_tokens(&["E-COMM"]),
        ..crate::rules::blank("rule-card".into(), 0, 1)
    };
    db.write(
        Op::new(
            "Add rule",
            vec![Change::insert(crate::rules::store::RULES, &rule).unwrap()],
        ),
        Source::App,
    )
    .unwrap();
}

/// The value dates of the lines that have a decision, oldest first.
fn decided_dates(db: &Db) -> Vec<String> {
    let decisions = db.read(crate::rules::store::decisions).unwrap();
    let mut dates: Vec<String> = db
        .read(store::all_transactions)
        .unwrap()
        .into_iter()
        .filter(|l| decisions.contains_key(&l.id))
        .map(|l| l.value_date)
        .collect();
    dates.sort();
    dates
}

#[test]
fn a_rule_decides_every_line_it_matches_while_all_years_are_open() {
    let (dir, db) = open_with_accounts_and_year();
    set_year_state(&db, 2025, YearState::Open);
    store_card_rule(&db);

    imported(&db, dir.path(), &two_year_statement());

    assert_eq!(
        decided_dates(&db),
        vec!["2025-12-30", "2026-01-07", "2026-01-10"]
    );
}

#[test]
fn a_statement_with_lines_of_a_closed_and_an_open_year_gives_the_closed_line_only_the_ignore() {
    let (dir, db) = open_with_accounts_and_year();
    set_year_state(&db, 2025, YearState::Closed);
    store_card_rule(&db);

    let row = imported(&db, dir.path(), &two_year_statement());

    assert_eq!(lines_of(&db, &row.id).len(), 8);
    assert_eq!(
        decided_dates(&db),
        vec!["2025-12-30", "2026-01-07", "2026-01-10"]
    );
}

#[test]
fn an_item_rule_decides_only_the_open_years_lines_of_a_statement_spanning_a_closed_year() {
    let (dir, db) = open_with_accounts_and_year();
    set_year_state(&db, 2025, YearState::Closed);
    store_rule(&db, "E-COMM", Action::Anv);

    imported(&db, dir.path(), &two_year_statement());

    assert_eq!(decided_dates(&db), vec!["2026-01-07", "2026-01-10"]);
}

fn store_rule(db: &Db, token: &str, action: Action) {
    let rule = crate::rules::store::RuleRow {
        contains: crate::rules::encode_tokens(&[token]),
        action,
        item_key: (action == Action::Anv).then(|| "books".to_string()),
        ..crate::rules::blank("rule-1".into(), 0, 1)
    };
    db.write(
        Op::new(
            "Add rule",
            vec![Change::insert(crate::rules::store::RULES, &rule).unwrap()],
        ),
        Source::App,
    )
    .unwrap();
}

fn decisions(db: &Db) -> HashMap<String, DecisionRow> {
    db.read(crate::rules::store::decisions).unwrap()
}

fn line_with(db: &Db, needle: &str) -> TransactionRow {
    db.read(store::all_transactions)
        .unwrap()
        .into_iter()
        .find(|l| format!("{} {}", l.text, l.extra).contains(needle))
        .unwrap_or_else(|| panic!("no line with {needle}"))
}

fn decision_for(db: &Db, needle: &str) -> Option<DecisionRow> {
    decisions(db).remove(&line_with(db, needle).id)
}

fn streamflix_subscription(db: &Db) -> String {
    add_subscription(db, &subscription_form("Streamflix", "STREAMFLIX", "12.99"))
}

#[test]
fn a_statement_imported_after_a_subscription_decides_its_exact_charge_as_that_subscription() {
    let (dir, db) = open_with_accounts_and_year();
    let id = streamflix_subscription(&db);

    imported(&db, dir.path(), &october());

    let charge = line_with(&db, "STREAMFLIX");
    assert_eq!(
        decision_for(&db, "STREAMFLIX"),
        Some(DecisionRow {
            id: charge.id,
            kind: Action::Subscription,
            item_key: None,
            subscription_id: Some(id.clone()),
            document_id: None,
            rule_id: Some(id),
            decided_at: NOW,
        })
    );
    assert_eq!(decisions(&db).len(), 1);
}

#[test]
fn a_rule_that_matches_an_imported_line_wins_over_a_subscription() {
    let (dir, db) = open_with_accounts_and_year();
    streamflix_subscription(&db);
    store_card_rule(&db);

    imported(&db, dir.path(), &october());

    let decision = decision_for(&db, "STREAMFLIX").unwrap();
    assert_eq!(
        (decision.kind, decision.subscription_id, decision.rule_id),
        (Action::Ignore, None, Some("rule-card".to_string()))
    );
}

#[test]
fn a_period_a_charge_already_fills_is_not_charged_again_by_a_later_import() {
    let (dir, db) = open_with_accounts_and_year();
    streamflix_subscription(&db);
    imported(&db, dir.path(), &october());
    let mut household = demo_month(3, 2026, 10, 141_230);
    household.iban = "AT94 1999 9000 0000 0002".into();

    imported(&db, dir.path(), &household);

    let charges: Vec<_> = decisions(&db)
        .into_values()
        .filter(|d| d.kind == Action::Subscription)
        .collect();
    assert_eq!(charges.len(), 1);
}

#[test]
fn a_transfer_to_an_own_account_in_a_closed_year_is_ignored_on_import() {
    let (dir, db) = open_with_accounts_and_year();
    crate::rules::ensure_builtins(&db, NOW, Source::App).unwrap();
    set_year_state(&db, 2026, YearState::Closed);
    let mut statement = october();
    statement.lines.insert(1, household_transfer());

    imported(&db, dir.path(), &statement);

    let decision = decision_for(&db, "HOUSEHOLD").unwrap();
    assert_eq!(
        (decision.kind, decision.rule_id),
        (Action::Ignore, Some("builtin-transfers".to_string()))
    );
    assert_eq!(decisions(&db).len(), 1);
}

#[test]
fn a_line_an_ignore_rule_matches_in_a_closed_year_is_ignored_on_import() {
    let (dir, db) = open_with_accounts_and_year();
    store_rule(&db, "STREAMFLIX", Action::Ignore);
    set_year_state(&db, 2026, YearState::Closed);

    imported(&db, dir.path(), &october());

    assert_eq!(
        decision_for(&db, "STREAMFLIX").unwrap().kind,
        Action::Ignore
    );
    assert_eq!(decisions(&db).len(), 1);
}

#[test]
fn a_line_an_anv_rule_matches_in_a_closed_year_stays_waiting() {
    let (dir, db) = open_with_accounts_and_year();
    store_rule(&db, "STREAMFLIX", Action::Anv);
    set_year_state(&db, 2026, YearState::Closed);

    imported(&db, dir.path(), &october());

    assert_eq!(decisions(&db), HashMap::new());
}

#[test]
fn a_subscription_charge_in_a_closed_year_stays_waiting_on_import() {
    let (dir, db) = open_with_accounts_and_year();
    streamflix_subscription(&db);
    set_year_state(&db, 2026, YearState::Closed);

    imported(&db, dir.path(), &october());

    assert_eq!(decisions(&db), HashMap::new());
}

#[test]
fn a_statement_of_a_closed_year_is_stored_whole_and_only_a_rules_ignore_decides_its_lines() {
    let (dir, db) = open_with_accounts_and_year();
    set_year_state(&db, 2026, YearState::Closed);
    store_card_rule(&db);

    let row = imported(&db, dir.path(), &october());

    assert_eq!(lines_of(&db, &row.id).len(), 7);
    assert_eq!(decided_dates(&db), vec!["2026-10-07", "2026-10-10"]);
    assert_eq!(count(&db, "decisions"), 2);
}

#[test]
fn undoing_an_import_without_decisions_still_works_after_its_year_closed() {
    let (dir, db) = open_with_accounts_and_year();
    imported(&db, dir.path(), &october());
    set_year_state(&db, 2026, YearState::Closed);

    let undone = db.undo().unwrap().unwrap();

    assert_eq!(undone.label, "Import Statement Nr. 010/2026");
    assert_eq!(count(&db, "statements"), 0);
}

#[test]
fn a_queued_statement_is_taken_once_by_its_token() {
    let (dir, db) = open_with_accounts();
    let queue = ImportQueue::default();
    let first = queue.put(prepared(&db, dir.path(), &october()));
    let second = queue.put(prepared(&db, dir.path(), &october()));

    assert_ne!(first, second);
    let taken = queue.take(&first).unwrap();
    assert!(taken.skipped.is_empty());
    assert_eq!(taken.statements.len(), 1);
    assert_eq!(taken.statements[0].file, "statements/2026/private-010.pdf");
    assert!(queue.take(&first).is_none());
    assert!(queue.take(&second).is_some());
    assert!(queue.take("no-such-token").is_none());
}
