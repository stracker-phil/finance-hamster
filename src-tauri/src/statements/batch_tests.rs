use std::path::Path;

use super::batch;
use super::import::{self, ChainKind, ImportPreview, ImportQueue, Prepared};
use super::import_tests::{open_with_accounts, open_with_accounts_and_year};
use super::parse::{self, model::ParsedStatement};
use crate::date::DateOrder;
use crate::db::{Db, Source};
use crate::error::{AppError, AppResult};
use crate::platform::pdf::Pdf;
use crate::settings::NumberFormat;
use crate::test_support::statements::{
    Statement, StatementLine, batch_pdf, demo_month, notice_statement, pages_pdf,
    tampered_batch_pdf,
};
use crate::test_support::subscriptions::{add as add_subscription, form as subscription_form};

const NOW: i64 = 1_700_000_000;

/// August, September and October 2026 of Private, each starting with the balance the one before ended on.
fn three_months() -> Vec<Statement> {
    let august = demo_month(8, 2026, 8, 141_230);
    let september = demo_month(9, 2026, 9, august.new_balance());
    let october = demo_month(10, 2026, 10, september.new_balance());
    vec![august, september, october]
}

/// A month with 30 more entries, so it runs over several pages.
fn long_month(number: u32, month: u32, old_balance: i64) -> Statement {
    let mut statement = demo_month(number, 2026, month, old_balance);
    for i in 0..30 {
        statement.lines.push(StatementLine {
            text: format!("Rate {i}"),
            extra: vec!["A".into(), "B".into()],
            value_date: chrono::NaiveDate::from_ymd_opt(2026, month, 25).unwrap(),
            cents: -1_000,
        });
    }
    statement
}

fn numbers(prepared: &Prepared) -> Vec<u32> {
    prepared
        .statements
        .iter()
        .map(|p| p.parsed.number)
        .collect()
}

fn refusal(result: AppResult<Prepared>) -> String {
    match result {
        Err(AppError::InvalidInput(message)) => message,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn read_back(bytes: &[u8]) -> ParsedStatement {
    let pages = Pdf::from_bytes(bytes).unwrap().text_pages().unwrap();
    parse::parse(&pages).unwrap()
}

fn prepare(db: &Db, dir: &Path, statements: &[Statement]) -> Prepared {
    batch::prepare(db, dir, batch_pdf(statements)).unwrap()
}

fn import_single(db: &Db, dir: &Path, statement: &Statement) {
    let pending = import::prepare(db, dir, statement.pdf()).unwrap();
    import::commit(db, dir, pending, NOW, Source::Import).unwrap();
}

fn preview_of(db: &Db, prepared: &Prepared) -> ImportPreview {
    batch::preview(
        db,
        "token-1".into(),
        "batch.pdf".into(),
        prepared,
        NumberFormat::DotDecimal,
        DateOrder::DayFirst,
    )
    .unwrap()
}

fn count(db: &Db, table: &str) -> i64 {
    db.read(|c| Ok(c.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?))
        .unwrap()
}

fn pages_of(statements: &[Statement]) -> Vec<Vec<String>> {
    statements.iter().flat_map(Statement::text_pages).collect()
}

/// Nr. 004 with bookings over several pages, Nr. 005 without bookings (a notice), Nr. 006 with bookings; each
/// starts with the balance the one before ended on.
fn bookings_notice_bookings() -> [Statement; 3] {
    let april = long_month(4, 4, 141_230);
    let notice = notice_statement(
        5,
        chrono::NaiveDate::from_ymd_opt(2026, 5, 10).unwrap(),
        april.new_balance(),
    );
    let june = demo_month(6, 2026, 6, notice.new_balance());
    [april, notice, june]
}

/// The printed pages of each of the three: bookings, notice, bookings.
fn printed_parts(parts: &[Statement; 3]) -> [Vec<Vec<String>>; 3] {
    [
        parts[0].text_pages(),
        parts[1].notice_pages(),
        parts[2].text_pages(),
    ]
}

#[test]
fn a_notice_statement_in_a_batch_is_a_one_page_range_of_its_own_in_any_order() {
    let parts = printed_parts(&bookings_notice_bookings());

    for order in [[0, 1, 2], [2, 1, 0]] {
        let pages: Vec<Vec<String>> = order.iter().flat_map(|&i| parts[i].clone()).collect();
        let mut start = 0;
        let expected: Vec<_> = order
            .iter()
            .map(|&i| {
                let range = start..start + parts[i].len();
                start = range.end;
                range
            })
            .collect();

        assert_eq!(parse::split(&pages), expected, "{order:?}");
    }
    assert_eq!(parts[1].len(), 1);
}

#[test]
fn a_batch_with_a_notice_statement_prepares_every_statement_with_a_file_of_its_own() {
    let (dir, db) = open_with_accounts();
    let parts = printed_parts(&bookings_notice_bookings());
    let bytes = pages_pdf(parts.iter().flatten().cloned().collect());

    let prepared = batch::prepare(&db, dir.path(), bytes).unwrap();

    assert_eq!(numbers(&prepared), vec![4, 5, 6]);
    assert!(prepared.skipped.is_empty());
    let lines: Vec<usize> = prepared
        .statements
        .iter()
        .map(|p| p.parsed.lines.len())
        .collect();
    assert_eq!(lines, [37, 0, 7]);
    let files: Vec<&str> = prepared
        .statements
        .iter()
        .map(|p| p.file.as_str())
        .collect();
    assert_eq!(
        files,
        [
            "statements/2026/private-004.pdf",
            "statements/2026/private-005.pdf",
            "statements/2026/private-006.pdf"
        ]
    );
    let notice = &prepared.statements[1];
    assert_eq!(notice.pages, 1);
    assert_eq!(read_back(&notice.bytes).number, 5);
    assert_eq!(preview_of(&db, &prepared).chain, ChainKind::Continues);
}

#[test]
fn a_notice_statement_imports_alone_as_a_statement_without_transactions() {
    let (dir, db) = open_with_accounts();
    let notice = bookings_notice_bookings()[1].clone();

    let pending = import::prepare(&db, dir.path(), notice.notice_pdf()).unwrap();
    import::commit(&db, dir.path(), pending, NOW, Source::Import).unwrap();

    assert_eq!(count(&db, "statements"), 1);
    assert_eq!(count(&db, "transactions"), 0);
}

#[test]
fn a_single_statement_is_one_range_of_all_its_pages() {
    let one = demo_month(10, 2026, 10, 141_230);
    assert_eq!(parse::split(&one.text_pages()), vec![0..1]);

    let long = long_month(10, 10, 141_230);
    let n = long.text_pages().len();
    assert!(n >= 3);
    assert_eq!(parse::split(&long.text_pages()), vec![0..n]);
}

#[test]
fn a_batch_splits_at_each_first_page_and_covers_every_page() {
    let months = [
        demo_month(8, 2026, 8, 141_230),
        long_month(9, 9, 313_542),
        demo_month(10, 2026, 10, 400_000),
    ];
    let middle = months[1].text_pages().len();
    let pages = pages_of(&months);

    assert_eq!(
        parse::split(&pages),
        vec![0..1, 1..1 + middle, 1 + middle..2 + middle]
    );
    assert_eq!(pages.len(), 2 + middle);
}

#[test]
fn pages_of_an_unknown_layout_stay_one_range() {
    let pages = vec![vec!["Some invoice".to_string()]; 3];
    assert_eq!(parse::split(&pages), vec![0..3]);
}

#[test]
fn a_single_statement_file_prepares_as_one_statement_without_skipped() {
    let (dir, db) = open_with_accounts();

    let prepared = prepare(&db, dir.path(), &[demo_month(10, 2026, 10, 141_230)]);

    assert_eq!(numbers(&prepared), vec![10]);
    assert!(prepared.skipped.is_empty());
    assert_eq!(
        prepared.statements[0].file,
        "statements/2026/private-010.pdf"
    );
}

#[test]
fn a_shuffled_batch_is_sorted_by_number_with_a_file_and_page_count_each() {
    let (dir, db) = open_with_accounts();
    let [august, september, october] = three_months().try_into().unwrap();
    let september = long_month(9, 9, september.old_balance);

    let prepared = prepare(
        &db,
        dir.path(),
        &[october.clone(), august.clone(), september.clone()],
    );

    assert_eq!(numbers(&prepared), vec![8, 9, 10]);
    assert!(prepared.skipped.is_empty());
    let files: Vec<&str> = prepared
        .statements
        .iter()
        .map(|p| p.file.as_str())
        .collect();
    assert_eq!(
        files,
        [
            "statements/2026/private-008.pdf",
            "statements/2026/private-009.pdf",
            "statements/2026/private-010.pdf"
        ]
    );
    let pages: Vec<u32> = prepared.statements.iter().map(|p| p.pages).collect();
    assert_eq!(pages, [1, september.text_pages().len() as u32, 1]);
}

#[test]
fn every_statement_of_a_batch_gets_a_pdf_of_its_own_pages() {
    let (dir, db) = open_with_accounts();
    let [august, september, october] = three_months().try_into().unwrap();
    let september = long_month(9, 9, september.old_balance);
    let originals = [august.clone(), september.clone(), october.clone()];

    let prepared = prepare(&db, dir.path(), &originals);

    for (pending, original) in prepared.statements.iter().zip(&originals) {
        let alone = read_back(&original.pdf());
        let own = read_back(&pending.bytes);
        assert_eq!(own.number, original.number, "{}", original.number);
        assert_eq!(own.lines, alone.lines, "{}", original.number);
        assert_eq!(
            Pdf::from_bytes(&pending.bytes).unwrap().page_count() as u32,
            pending.pages,
            "{}",
            original.number
        );
    }
}

#[test]
fn a_batch_orders_accounts_by_name_before_numbers() {
    let (dir, db) = open_with_accounts();
    let mut household = demo_month(9, 2026, 9, 50_000);
    household.iban = "AT94 1999 9000 0000 0002".into();

    let prepared = prepare(
        &db,
        dir.path(),
        &[demo_month(10, 2026, 10, 141_230), household],
    );

    let accounts: Vec<(&str, u32)> = prepared
        .statements
        .iter()
        .map(|p| (p.account.name.as_str(), p.parsed.number))
        .collect();
    assert_eq!(accounts, [("Household", 9), ("Private", 10)]);
}

#[test]
fn two_accounts_whose_names_slug_alike_get_different_file_names_in_one_batch() {
    use crate::accounts::{self, AccountRow};
    use crate::db::{Change, Op};
    let (dir, db) = open_with_accounts();
    let before = db
        .read(accounts::rows)
        .unwrap()
        .into_iter()
        .find(|a| a.id == "account-2")
        .unwrap();
    let after = AccountRow {
        name: "PRIVATE".into(),
        ..before.clone()
    };
    db.write(
        Op::new(
            "Rename account",
            vec![Change::update(accounts::TABLE, &before, &after).unwrap()],
        ),
        Source::Seed,
    )
    .unwrap();
    let mut second = demo_month(10, 2026, 10, 50_000);
    second.iban = "AT94 1999 9000 0000 0002".into();

    let prepared = prepare(
        &db,
        dir.path(),
        &[demo_month(10, 2026, 10, 141_230), second],
    );

    let mut files: Vec<&str> = prepared
        .statements
        .iter()
        .map(|p| p.file.as_str())
        .collect();
    files.sort();
    assert_eq!(
        files,
        [
            "statements/2026/private-010-2.pdf",
            "statements/2026/private-010.pdf"
        ]
    );
}

#[test]
fn a_statement_that_is_already_imported_is_left_out_and_named() {
    let (dir, db) = open_with_accounts();
    let months = three_months();
    import_single(&db, dir.path(), &months[1]);

    let prepared = prepare(&db, dir.path(), &months);

    assert_eq!(numbers(&prepared), vec![8, 10]);
    assert_eq!(prepared.skipped, vec!["Nr. 009/2026".to_string()]);
}

#[test]
fn a_number_repeated_inside_the_file_is_left_out_once() {
    let (dir, db) = open_with_accounts();
    let october = demo_month(10, 2026, 10, 141_230);

    let prepared = prepare(
        &db,
        dir.path(),
        &[october.clone(), demo_month(8, 2026, 8, 100), october],
    );

    assert_eq!(numbers(&prepared), vec![8, 10]);
    assert_eq!(prepared.skipped, vec!["Nr. 010/2026".to_string()]);
}

#[test]
fn a_batch_of_only_imported_statements_is_refused() {
    let (dir, db) = open_with_accounts();
    let months = three_months();
    for statement in &months {
        import_single(&db, dir.path(), statement);
    }

    let message = refusal(batch::prepare(&db, dir.path(), batch_pdf(&months)));

    assert_eq!(
        message,
        "All 3 statements in this file are already imported"
    );
}

#[test]
fn a_statement_of_an_unknown_iban_refuses_the_whole_file_and_names_its_page() {
    let (dir, db) = open_with_accounts();
    let mut stranger = demo_month(9, 2026, 9, 100_000);
    stranger.iban = "AT61 1904 3002 3457 3201".into();
    let statements = [demo_month(8, 2026, 8, 141_230), stranger];

    let message = refusal(batch::prepare(&db, dir.path(), batch_pdf(&statements)));

    assert!(
        message.starts_with("The statement from page 2: No account has the IBAN "),
        "{message}"
    );
}

#[test]
fn a_statement_that_does_not_add_up_refuses_the_whole_file_and_names_its_page() {
    let (dir, db) = open_with_accounts();
    let [august, september, october] = three_months().try_into().unwrap();
    let september = long_month(9, 9, september.old_balance);
    let statements = [august, september, october];

    let message = refusal(batch::prepare(
        &db,
        dir.path(),
        tampered_batch_pdf(&statements, 1, 1, -90_000),
    ));

    assert!(
        message.starts_with("The statement from page 2: The statement doesn't add up."),
        "{message}"
    );
}

#[test]
fn a_batch_previews_its_count_lines_span_pages_and_balance() {
    let (dir, db) = open_with_accounts();
    let months = three_months();
    let last_value_date = months[2].lines.iter().map(|l| l.value_date).max().unwrap();
    let prepared = prepare(&db, dir.path(), &months);

    let preview = preview_of(&db, &prepared);

    assert_eq!(
        preview,
        ImportPreview {
            token: "token-1".into(),
            file_name: "batch.pdf".into(),
            summary: format!(
                "3 statements · Nr. 008/2026 – Nr. 010/2026 · 3 pages · 1 Aug – {}",
                last_value_date.format("%-d %b %Y")
            ),
            account_name: "Private".into(),
            statements: 3,
            skipped: None,
            lines: 21,
            balance: "1,412.30 → 6,581.66".into(),
            chain: ChainKind::Continues,
            chain_title: "The statements continue without a gap".into(),
            chain_detail: "Each old balance equals the new balance before it.".into(),
            file: "statements/2026/private-008.pdf".into(),
        }
    );
}

#[test]
fn a_batch_missing_a_statement_previews_a_gap_before_the_one_after_it() {
    let (dir, db) = open_with_accounts();
    let months = three_months();
    let without_september = [months[0].clone(), months[2].clone()];
    let prepared = prepare(&db, dir.path(), &without_september);

    let preview = preview_of(&db, &prepared);

    assert_eq!(preview.chain, ChainKind::Gap);
    assert_eq!(preview.chain_title, "A statement has a gap before it");
    assert_eq!(
        preview.chain_detail,
        "Before Nr. 010/2026; they import, and the account shows the gaps."
    );
    assert_eq!(preview.statements, 2);
}

#[test]
fn a_batch_continuing_an_imported_statement_has_no_gap() {
    let (dir, db) = open_with_accounts();
    let months = three_months();
    import_single(&db, dir.path(), &months[0]);
    let prepared = prepare(&db, dir.path(), &months[1..]);

    assert_eq!(preview_of(&db, &prepared).chain, ChainKind::Continues);
}

#[test]
fn skipped_statements_are_named_in_the_preview() {
    let (dir, db) = open_with_accounts();
    let months = three_months();
    import_single(&db, dir.path(), &months[1]);
    let prepared = prepare(&db, dir.path(), &months);

    let preview = preview_of(&db, &prepared);

    assert_eq!(preview.statements, 2);
    assert_eq!(
        preview.skipped.as_deref(),
        Some("Nr. 009/2026 is already imported and left out.")
    );
    assert_eq!(preview.chain, ChainKind::Continues);
}

#[test]
fn a_batch_for_two_accounts_names_both_and_sums_each_balance() {
    let (dir, db) = open_with_accounts();
    let mut household = demo_month(9, 2026, 9, 50_000);
    household.iban = "AT94 1999 9000 0000 0002".into();
    let prepared = prepare(
        &db,
        dir.path(),
        &[demo_month(10, 2026, 10, 141_230), household],
    );

    let preview = preview_of(&db, &prepared);

    assert_eq!(preview.account_name, "Household, Private");
    assert_eq!(preview.balance, "500.00 → 2,223.12 · 1,412.30 → 3,135.42");
    assert_eq!(preview.chain, ChainKind::Continues);
}

#[test]
fn a_single_statement_previews_as_before_with_one_statement_and_nothing_skipped() {
    let (dir, db) = open_with_accounts();
    let prepared = prepare(&db, dir.path(), &[demo_month(10, 2026, 10, 141_230)]);

    let preview = preview_of(&db, &prepared);

    assert_eq!(preview.statements, 1);
    assert_eq!(preview.skipped, None);
    assert_eq!(
        preview.summary,
        "Kontoauszug Nr. 010/2026 · 1 page · 1 Oct – 21 Oct 2026"
    );
    assert_eq!(preview.chain, ChainKind::First);
}

#[test]
fn committing_a_batch_stores_every_statement_and_its_lines_as_one_op() {
    let (dir, db) = open_with_accounts();
    let prepared = prepare(&db, dir.path(), &three_months());

    let written = batch::commit(&db, dir.path(), prepared, NOW, Source::Import).unwrap();

    assert_eq!(written.label, "Import 3 Statements");
    assert_eq!(count(&db, "statements"), 3);
    assert_eq!(count(&db, "transactions"), 21);
    for number in [8, 9, 10] {
        let path = dir
            .path()
            .join(format!("statements/2026/private-{number:03}.pdf"));
        assert_eq!(
            read_back(&std::fs::read(&path).unwrap()).number,
            number,
            "{number}"
        );
    }
}

#[test]
fn undoing_a_batch_import_removes_all_its_statements_at_once() {
    let (dir, db) = open_with_accounts();
    let prepared = prepare(&db, dir.path(), &three_months());
    batch::commit(&db, dir.path(), prepared, NOW, Source::Import).unwrap();

    let undone = db.undo().unwrap().unwrap();

    assert_eq!(undone.label, "Import 3 Statements");
    assert_eq!(count(&db, "statements"), 0);
    assert_eq!(count(&db, "transactions"), 0);
}

#[test]
fn committing_one_statement_is_the_single_import() {
    let (dir, db) = open_with_accounts();
    let prepared = prepare(&db, dir.path(), &[demo_month(10, 2026, 10, 141_230)]);

    let written = batch::commit(&db, dir.path(), prepared, NOW, Source::Import).unwrap();

    assert_eq!(written.label, "Import Statement Nr. 010/2026");
    assert_eq!(count(&db, "statements"), 1);
    assert_eq!(count(&db, "transactions"), 7);
}

#[test]
fn a_queued_batch_comes_back_whole_by_its_token() {
    let (dir, db) = open_with_accounts();
    let months = three_months();
    import_single(&db, dir.path(), &months[1]);
    let prepared = prepare(&db, dir.path(), &months);
    let queue = ImportQueue::default();

    let token = queue.put(prepared);
    let taken = queue.take(&token).unwrap();

    assert_eq!(numbers(&taken), vec![8, 10]);
    assert_eq!(taken.skipped, vec!["Nr. 009/2026".to_string()]);
    assert!(queue.take(&token).is_none());
}

#[test]
fn extracting_a_page_range_gives_a_pdf_of_exactly_those_pages() {
    let months = [
        demo_month(8, 2026, 8, 141_230),
        long_month(9, 9, 313_542),
        demo_month(10, 2026, 10, 400_000),
    ];
    let middle = months[1].text_pages().len();
    let pdf = Pdf::from_bytes(&batch_pdf(&months)).unwrap();
    let pages = pdf.text_pages().unwrap();

    let extracted = Pdf::from_bytes(&pdf.extract(1..1 + middle).unwrap()).unwrap();

    assert_eq!(extracted.page_count(), middle);
    assert_eq!(extracted.text_pages().unwrap(), pages[1..1 + middle]);
}

#[test]
fn extracting_pages_the_pdf_does_not_have_is_not_found() {
    let pdf = Pdf::from_bytes(&demo_month(10, 2026, 10, 141_230).pdf()).unwrap();

    assert!(matches!(pdf.extract(0..3), Err(AppError::NotFound(_))));
}

/// The value dates of the lines decided as charges of the subscription, oldest first.
fn charged_dates(db: &Db, subscription_id: &str) -> Vec<String> {
    let decisions = db.read(crate::rules::store::decisions).unwrap();
    let mut dates: Vec<String> = db
        .read(crate::statements::store::all_transactions)
        .unwrap()
        .into_iter()
        .filter(|l| {
            decisions
                .get(&l.id)
                .is_some_and(|d| d.subscription_id.as_deref() == Some(subscription_id))
        })
        .map(|l| l.value_date)
        .collect();
    dates.sort();
    dates
}

fn streamflix_subscription(db: &Db) -> String {
    add_subscription(db, &subscription_form("Streamflix", "STREAMFLIX", "12.99"))
}

#[test]
fn a_batch_of_two_monthly_statements_charges_the_subscription_in_each() {
    let (dir, db) = open_with_accounts_and_year();
    let id = streamflix_subscription(&db);
    let september = demo_month(9, 2026, 9, 141_230);
    let october = demo_month(10, 2026, 10, september.new_balance());

    let prepared = prepare(&db, dir.path(), &[september, october]);
    batch::commit(&db, dir.path(), prepared, NOW, Source::Import).unwrap();

    assert_eq!(charged_dates(&db, &id), ["2026-09-07", "2026-10-07"]);
}

#[test]
fn two_charges_in_one_period_across_a_batch_are_charged_once() {
    let (dir, db) = open_with_accounts_and_year();
    let id = streamflix_subscription(&db);
    let september = demo_month(9, 2026, 9, 141_230);
    let mut october = demo_month(10, 2026, 10, september.new_balance());
    october.lines.insert(
        4,
        StatementLine {
            text: format!("E-COMM {:>8} AT  K1   09.10. 00:00", "12,99"),
            extra: vec!["STREAMFLIX WIEN 1010 040".into()],
            value_date: chrono::NaiveDate::from_ymd_opt(2026, 10, 9).unwrap(),
            cents: -1_299,
        },
    );

    let prepared = prepare(&db, dir.path(), &[september, october]);
    batch::commit(&db, dir.path(), prepared, NOW, Source::Import).unwrap();

    assert_eq!(charged_dates(&db, &id), ["2026-09-07", "2026-10-07"]);
}
