use chrono::{Datelike, NaiveDate};

use super::days::{DayCover, DayState};
use super::import;
use super::import_tests::{october, open_with_accounts};
use super::view::{AccountCoverage, AccountState, Coverage, coverage, year_coverage};
use crate::date::DateOrder;
use crate::db::{Db, Source};
use crate::rules::store::Action;
use crate::rules::{RuleForm, save};
use crate::test_support::demo::seed_if_empty;
use crate::test_support::statements::{Statement, StatementLine, demo_month, notice_statement};
use crate::test_support::temp_config_dir;

pub(super) fn day(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn today() -> NaiveDate {
    day(2026, 11, 13)
}

pub(super) fn seeded() -> (tempfile::TempDir, Db) {
    let dir = temp_config_dir();
    let db = Db::open(dir.path()).unwrap();
    seed_if_empty(&db, dir.path(), today()).unwrap();
    (dir, db)
}

/// A rule that ignores every line of `account-1`, so its lines arrive decided.
fn ignore_everything_of_private(db: &Db) {
    let form = RuleForm {
        contains: vec![],
        amount: None,
        tolerance: None,
        account_id: Some("account-1".into()),
        own_counterparty: false,
        action: Action::Ignore,
        item_key: None,
    };
    save(db, None, &form, 0, Source::Ui).unwrap();
}

pub(super) fn import_statement(db: &Db, dir: &std::path::Path, statement: &Statement) {
    let pending = import::prepare(db, dir, statement.pdf()).unwrap();
    import::commit(db, dir, pending, 0, Source::Import).unwrap();
}

/// A month's statement ending on `to`, without the lines booked after it.
fn ending(number: u32, month: u32, to: NaiveDate, old_balance: i64) -> Statement {
    let mut statement = demo_month(number, 2026, month, old_balance);
    statement.to = to;
    statement.lines.retain(|l| l.value_date <= to);
    statement
}

/// `ending`, with one more booking on `to`, so the statement's last booking is that day.
fn ending_on_a_booking(number: u32, month: u32, to: NaiveDate, old_balance: i64) -> Statement {
    let mut statement = ending(number, month, to, old_balance);
    statement.lines.push(StatementLine {
        text: "Entgelt".into(),
        extra: Vec::new(),
        value_date: to,
        cents: -250,
    });
    statement
}

const BEHIND_AFTER_DAYS: u32 = 30;

fn overview(db: &Db) -> Coverage {
    coverage(db, today(), "", DateOrder::DayFirst, BEHIND_AFTER_DAYS).unwrap()
}

fn overview_behind_after(db: &Db, days: u32) -> Coverage {
    coverage(db, today(), "", DateOrder::DayFirst, days).unwrap()
}

fn account<'a>(coverage: &'a Coverage, name: &str) -> &'a AccountCoverage {
    coverage
        .accounts
        .iter()
        .find(|a| a.name == name)
        .unwrap_or_else(|| panic!("no account {name}"))
}

fn count(account: &AccountCoverage, state: DayState) -> usize {
    account.days.iter().filter(|d| d.state == state).count()
}

fn covered(account: &AccountCoverage) -> usize {
    count(account, DayState::Done) + count(account, DayState::Waiting)
}

fn at<'a>(account: &'a AccountCoverage, iso: &str) -> &'a DayCover {
    account
        .days
        .iter()
        .find(|d| d.date == iso)
        .unwrap_or_else(|| panic!("no day {iso}"))
}

/// Sets the opening and closing day of the account, keeping its other fields.
fn set_span(db: &Db, id: &str, opened: Option<&str>, closed: Option<&str>) {
    let account = db
        .read(crate::accounts::rows)
        .unwrap()
        .into_iter()
        .find(|a| a.id == id)
        .unwrap();
    crate::accounts::edit(
        db,
        id,
        crate::accounts::AccountEdit {
            name: account.name,
            bank: account.bank,
            own: account.own,
            statement_name: account.statement_name,
            opened_on: opened.map(Into::into),
            closed_on: closed.map(Into::into),
        },
    )
    .unwrap();
}

#[test]
fn the_month_heads_run_january_to_december_with_only_january_marked() {
    let (_dir, db) = seeded();

    let heads = overview(&db).months;

    let labels: Vec<&str> = heads.iter().map(|m| m.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"
        ]
    );
    let januaries: Vec<usize> = heads
        .iter()
        .enumerate()
        .filter(|(_, m)| m.january)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(januaries, vec![0]);
}

#[test]
fn each_month_head_names_the_week_column_of_its_first_day() {
    let (_dir, db) = seeded();

    let columns: Vec<u32> = overview(&db).months.iter().map(|m| m.column).collect();

    assert_eq!(columns, [0, 4, 8, 13, 17, 22, 26, 30, 35, 39, 43, 48]);
}

#[test]
fn the_grid_geometry_and_today_travel_with_the_overview() {
    let (_dir, db) = seeded();

    let value = serde_json::to_value(overview(&db)).unwrap();

    assert_eq!(value["lead"], 3);
    assert_eq!(value["weeks"], 53);
    assert_eq!(value["today"], "2026-11-13");
    assert_eq!(overview_of_year(&db, 2025).weeks, 53);
    assert_eq!(overview_of_year(&db, 2025).lead, 2);
    assert_eq!(overview_of_year(&db, 2027).lead, 4);
}

#[test]
fn every_account_has_a_cover_for_every_day_of_the_year() {
    let (_dir, db) = seeded();

    let overview = overview(&db);

    let names: Vec<&str> = overview.accounts.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Private", "Household", "Business"]);
    for account in &overview.accounts {
        assert_eq!(account.days.len(), 365, "{}", account.name);
        assert_eq!(account.days[0].date, "2026-01-01", "{}", account.name);
        assert_eq!(account.days[364].date, "2026-12-31", "{}", account.name);
    }
    let leap = overview_of_year(&db, 2024);
    assert_eq!(account(&leap, "Private").days.len(), 366);
}

#[test]
fn private_is_covered_to_its_last_booking_then_pending_up_to_today_then_later() {
    let (_dir, db) = seeded();
    let overview = overview(&db);
    let private = account(&overview, "Private");

    assert_eq!(covered(private), 314);
    assert_eq!(count(private, DayState::Pending), 3);
    assert_eq!(count(private, DayState::Later), 48);
    assert_eq!(count(private, DayState::Missing), 0);
    assert_eq!(count(private, DayState::Outside), 0);
    assert!(matches!(
        at(private, "2026-11-10").state,
        DayState::Done | DayState::Waiting
    ));
    assert_eq!(
        at(private, "2026-11-11").tip,
        "Wed, 11 Nov 2026 · not imported yet"
    );
    assert_eq!(at(private, "2026-11-13").state, DayState::Pending);
    assert_eq!(
        at(private, "2026-11-14").tip,
        "Sat, 14 Nov 2026 · still ahead"
    );
    assert_eq!(at(private, "2026-11-14").state, DayState::Later);
}

#[test]
fn the_days_of_a_statement_that_was_never_imported_are_missing() {
    let (_dir, db) = seeded();
    let overview = overview(&db);
    let household = account(&overview, "Household");

    assert_eq!(count(household, DayState::Missing), 35);
    assert_eq!(count(household, DayState::Done), 276);
    assert_eq!(count(household, DayState::Pending), 6);
    assert_eq!(count(household, DayState::Later), 48);
    for (iso, state) in [
        ("2026-01-01", DayState::Done),
        ("2026-01-02", DayState::Done),
        ("2026-01-25", DayState::Done),
        ("2026-01-26", DayState::Missing),
        ("2026-03-01", DayState::Missing),
        ("2026-03-02", DayState::Done),
    ] {
        assert_eq!(at(household, iso).state, state, "{iso}");
    }
    assert_eq!(
        at(household, "2026-01-26").tip,
        "Mon, 26 Jan 2026 · no statement covers this day"
    );
}

#[test]
fn an_opening_day_leaves_the_days_before_it_outside_with_no_tip() {
    let (_dir, db) = seeded();
    set_span(&db, "demo-account-3", Some("2026-09-04"), None);

    let overview = overview(&db);
    let business = account(&overview, "Business");

    assert_eq!(count(business, DayState::Outside), 246);
    assert_eq!(count(business, DayState::Missing), 0);
    assert_eq!(covered(business), 68);
    assert_eq!(count(business, DayState::Pending), 3);
    assert_eq!(count(business, DayState::Later), 48);
    assert_eq!(at(business, "2026-09-03").state, DayState::Outside);
    assert_eq!(at(business, "2026-09-03").tip, "");
    assert!(matches!(
        at(business, "2026-09-04").state,
        DayState::Done | DayState::Waiting
    ));
}

#[test]
fn a_closing_day_leaves_the_days_after_it_outside_even_those_still_ahead() {
    let (_dir, db) = seeded();
    set_span(&db, "demo-account-1", None, Some("2026-06-30"));

    let overview = overview(&db);
    let private = account(&overview, "Private");

    assert_eq!(covered(private), 181);
    assert_eq!(count(private, DayState::Outside), 184);
    assert_eq!(count(private, DayState::Pending), 0);
    assert_eq!(count(private, DayState::Later), 0);
    assert_eq!(at(private, "2026-07-01").state, DayState::Outside);
}

#[test]
fn an_imported_notice_statement_covers_its_day_with_no_lines() {
    let (dir, db) = open_with_accounts();
    let notice = notice_statement(5, day(2026, 3, 15), 141_230);
    let pending = import::prepare(&db, dir.path(), notice.notice_pdf()).unwrap();
    import::commit(&db, dir.path(), pending, 0, Source::Import).unwrap();

    let overview = overview(&db);
    let private = account(&overview, "Private");

    assert_eq!(at(private, "2026-03-14").state, DayState::Missing);
    assert_eq!(at(private, "2026-03-15").state, DayState::Done);
    assert_eq!(
        at(private, "2026-03-15").tip,
        "Sun, 15 Mar 2026 · no lines · Nr. 005/2026"
    );
    assert_eq!(at(private, "2026-03-16").state, DayState::Pending);
}

#[test]
fn without_an_opening_day_the_days_before_the_first_statement_count_from_january_first() {
    let (dir, db) = open_with_accounts();
    import_statement(&db, dir.path(), &october());

    let overview = overview(&db);
    let private = account(&overview, "Private");

    assert_eq!(count(private, DayState::Missing), 273);
    assert_eq!(covered(private), 21);
    assert_eq!(count(private, DayState::Pending), 23);
    assert_eq!(count(private, DayState::Later), 48);
    assert_eq!(count(private, DayState::Outside), 0);
}

#[test]
fn an_opening_day_turns_the_days_before_the_first_statement_from_missing_to_outside() {
    let (dir, db) = open_with_accounts();
    import_statement(&db, dir.path(), &october());
    set_span(&db, "account-1", Some("2026-10-01"), None);

    let overview = overview(&db);
    let private = account(&overview, "Private");

    assert_eq!(count(private, DayState::Outside), 273);
    assert_eq!(count(private, DayState::Missing), 0);
    assert_eq!(covered(private), 21);
}

#[test]
fn a_day_is_waiting_while_a_line_is_undecided_and_done_once_every_line_is_decided() {
    let (dir, db) = open_with_accounts();
    import_statement(&db, dir.path(), &october());
    let overview_waiting = overview(&db);
    let waiting_day = at(account(&overview_waiting, "Private"), "2026-10-10");

    assert_eq!(waiting_day.state, DayState::Waiting);
    assert_eq!(waiting_day.level, 1);
    assert_eq!(
        waiting_day.tip,
        "Sat, 10 Oct 2026 · 1 line, 1 waiting · Nr. 010/2026"
    );

    let (dir, db) = open_with_accounts();
    ignore_everything_of_private(&db);
    import_statement(&db, dir.path(), &october());
    let overview_done = overview(&db);
    let done_day = at(account(&overview_done, "Private"), "2026-10-10");

    assert_eq!(done_day.state, DayState::Done);
    assert_eq!(done_day.tip, "Sat, 10 Oct 2026 · 1 line · Nr. 010/2026");
}

#[test]
fn a_covered_day_without_lines_is_done_and_says_so() {
    let (dir, db) = open_with_accounts();
    import_statement(&db, dir.path(), &october());

    let overview = overview(&db);
    let quiet = at(account(&overview, "Private"), "2026-10-02");

    assert_eq!(quiet.state, DayState::Done);
    assert_eq!(quiet.level, 0);
    assert_eq!(quiet.tip, "Fri, 2 Oct 2026 · no lines · Nr. 010/2026");
}

#[test]
fn day_tips_follow_the_date_order() {
    let (dir, db) = open_with_accounts();
    import_statement(&db, dir.path(), &october());

    let month_first = coverage(&db, today(), "", DateOrder::MonthFirst, BEHIND_AFTER_DAYS).unwrap();

    assert_eq!(
        at(account(&month_first, "Private"), "2026-10-02").tip,
        "Fri, Oct 2, 2026 · no lines · Nr. 010/2026"
    );
}

#[test]
fn the_current_day_counts_as_covered_when_the_last_booking_is_today() {
    let (dir, db) = open_with_accounts();
    ignore_everything_of_private(&db);
    import_statement(
        &db,
        dir.path(),
        &ending_on_a_booking(11, 11, today(), 141_230),
    );

    let overview = overview(&db);
    let private = account(&overview, "Private");

    assert_eq!(at(private, "2026-11-13").state, DayState::Done);
    assert_eq!(
        at(private, "2026-11-13").tip,
        "Fri, 13 Nov 2026 · 1 line · Nr. 011/2026"
    );
    assert_eq!(at(private, "2026-11-14").state, DayState::Later);
    assert_eq!(private.last, "Nr. 011 · until 13 Nov");
    assert_eq!(private.state, AccountState::Ok);
}

#[test]
fn a_statement_directly_after_another_covers_the_days_between_their_bookings_but_not_across_a_numbering_gap()
 {
    for (october_number, state, tip) in [
        (
            10,
            DayState::Done,
            "Fri, 25 Sep 2026 · no lines · Nr. 010/2026",
        ),
        (
            11,
            DayState::Missing,
            "Fri, 25 Sep 2026 · no statement covers this day",
        ),
    ] {
        let (dir, db) = open_with_accounts();
        let september = demo_month(9, 2026, 9, 141_230);
        import_statement(&db, dir.path(), &september);
        let october = demo_month(october_number, 2026, 10, september.new_balance());
        import_statement(&db, dir.path(), &october);

        let overview = overview(&db);
        let day = at(account(&overview, "Private"), "2026-09-25");

        assert_eq!(day.state, state, "Nr. {october_number}");
        assert_eq!(day.tip, tip, "Nr. {october_number}");
    }
}

#[test]
fn the_first_statement_of_a_new_year_covers_the_days_since_the_last_of_the_year_before() {
    let (dir, db) = open_with_accounts();
    let december = demo_month(12, 2025, 12, 141_230);
    import_statement(&db, dir.path(), &december);
    import_statement(
        &db,
        dir.path(),
        &demo_month(1, 2026, 1, december.new_balance()),
    );

    let overview = overview_of_year(&db, 2025);
    let day = at(account(&overview, "Private"), "2025-12-25");

    assert_eq!(day.state, DayState::Done);
    assert_eq!(day.tip, "Thu, 25 Dec 2025 · no lines · Nr. 001/2026");
}

#[test]
fn an_account_whose_first_statement_is_number_one_is_not_missing_a_statement_for_january_first() {
    let (dir, db) = open_with_accounts();
    ignore_everything_of_private(&db);
    import_statement(
        &db,
        dir.path(),
        &ending_on_a_booking(1, 1, today(), 141_230),
    );

    let overview = overview(&db);
    let private = account(&overview, "Private");

    assert_eq!(at(private, "2026-01-01").state, DayState::Done);
    assert!(at(private, "2026-01-01").tip.ends_with("Nr. 001/2026"));
    assert_eq!(private.note, None);
    assert_eq!(private.state, AccountState::Ok);
    assert_eq!(private.state_label, "Up to date");
}

#[test]
fn the_last_statement_is_named_with_its_number_and_end_day() {
    let (_dir, db) = seeded();
    let overview = overview(&db);

    assert_eq!(account(&overview, "Private").last, "Nr. 011 · until 10 Nov");
    assert_eq!(
        account(&overview, "Business").last,
        "Nr. 011 · until 10 Nov"
    );
}

#[test]
fn an_account_is_behind_only_after_the_reminder_days_since_its_last_statements_end() {
    for (behind_after, days_ago, state, label) in [
        (30, 0, AccountState::Ok, "Up to date"),
        (30, 30, AccountState::Ok, "Up to date"),
        (30, 31, AccountState::Behind, "31 days behind"),
        (7, 7, AccountState::Ok, "Up to date"),
        (7, 8, AccountState::Behind, "8 days behind"),
        (0, 1, AccountState::Behind, "1 days behind"),
    ] {
        let (dir, db) = open_with_accounts();
        ignore_everything_of_private(&db);
        let end = today() - chrono::Days::new(days_ago);
        import_statement(
            &db,
            dir.path(),
            &ending_on_a_booking(10, end.month(), end, 141_230),
        );

        let overview = overview_behind_after(&db, behind_after);
        let private = account(&overview, "Private");

        assert_eq!(private.state, state, "{behind_after}: {days_ago} days");
        assert_eq!(
            private.state_label, label,
            "{behind_after}: {days_ago} days"
        );
    }
}

#[test]
fn the_seeded_demo_accounts_are_current_but_have_lines_to_review() {
    let (_dir, db) = seeded();
    let overview = overview(&db);

    for (name, waiting) in [("Private", 10), ("Business", 3)] {
        let account = account(&overview, name);
        assert_eq!(account.state, AccountState::Review, "{name}");
        assert_eq!(account.to_review, waiting, "{name}");
        assert_eq!(
            account.state_label,
            format!("{waiting} to review"),
            "{name}"
        );
    }
}

#[test]
fn the_seeded_household_account_has_every_line_decided_but_a_missing_statement() {
    let (_dir, db) = seeded();
    let overview = overview(&db);

    let household = account(&overview, "Household");

    assert_eq!(household.to_review, 0);
    assert_eq!(household.state, AccountState::Gap);
    assert_eq!(household.state_label, "Statement missing");
}

#[test]
fn a_gap_in_the_chain_wins_over_lines_to_review() {
    let (dir, db) = open_with_accounts();
    import_statement(&db, dir.path(), &demo_month(9, 2026, 9, 141_230));
    import_statement(&db, dir.path(), &ending(11, 11, today(), 100_000));

    let overview = overview(&db);
    let private = account(&overview, "Private");

    assert!(private.to_review > 0);
    assert_eq!(private.state, AccountState::Gap);
    assert_eq!(private.state_label, "Statement missing");
}

#[test]
fn being_behind_wins_over_a_gap_in_the_chain() {
    let (_dir, db) = seeded();

    let overview = overview_behind_after(&db, 2);
    let household = account(&overview, "Household");

    assert_eq!(household.state, AccountState::Behind);
    let end = db
        .read(|c| super::store::statements_of(c, &household.id))
        .unwrap()
        .iter()
        .filter_map(|s| crate::date::parse(&s.to_date))
        .max()
        .unwrap();
    assert_eq!(
        household.state_label,
        format!("{} days behind", (today() - end).num_days())
    );
}

#[test]
fn an_up_to_date_account_with_undecided_lines_is_in_review() {
    let (dir, db) = open_with_accounts();
    import_statement(&db, dir.path(), &ending(11, 11, today(), 141_230));

    let overview = overview(&db);
    let private = account(&overview, "Private");

    assert_eq!(private.state, AccountState::Review);
    assert_eq!(private.to_review, 5);
    assert_eq!(private.state_label, "5 to review");
}

#[test]
fn being_behind_wins_over_lines_to_review() {
    let (dir, db) = open_with_accounts();
    let end = today() - chrono::Days::new(31);
    import_statement(
        &db,
        dir.path(),
        &ending_on_a_booking(10, end.month(), end, 141_230),
    );

    let overview = overview(&db);
    let private = account(&overview, "Private");

    assert!(private.to_review > 0);
    assert_eq!(private.state, AccountState::Behind);
    assert_eq!(private.state_label, "31 days behind");
}

#[test]
fn an_account_without_undecided_lines_has_nothing_to_review() {
    let (dir, db) = open_with_accounts();
    ignore_everything_of_private(&db);
    import_statement(&db, dir.path(), &ending(11, 11, today(), 141_230));

    assert_eq!(account(&overview(&db), "Private").to_review, 0);
}

#[test]
fn account_states_travel_as_snake_case_words() {
    for (state, word) in [
        (AccountState::Ok, "ok"),
        (AccountState::Behind, "behind"),
        (AccountState::Gap, "gap"),
        (AccountState::Review, "review"),
    ] {
        assert_eq!(serde_json::to_value(state).unwrap(), word, "{word}");
    }
}

#[test]
fn an_account_without_statements_is_behind_with_every_month_before_the_first_statement() {
    let (_dir, db) = open_with_accounts();

    let overview = overview(&db);

    assert_eq!(overview.accounts.len(), 3);
    for account in &overview.accounts {
        assert_eq!(account.last, "No statement yet", "{}", account.name);
        assert_eq!(account.state, AccountState::Behind, "{}", account.name);
        assert_eq!(account.state_label, "No statements", "{}", account.name);
        assert_eq!(account.note, None, "{}", account.name);
        assert_eq!(count(account, DayState::Pending), 317, "{}", account.name);
        assert_eq!(count(account, DayState::Later), 48, "{}", account.name);
        assert_eq!(
            at(account, "2026-11-10").tip,
            "Tue, 10 Nov 2026 · not imported yet"
        );
    }
}

#[test]
fn a_skipped_statement_number_is_a_note_naming_the_uncovered_days() {
    let (_dir, db) = seeded();
    let overview = overview(&db);

    assert_eq!(
        account(&overview, "Household").note.as_deref(),
        Some("Statement Nr. 002/2026 was never imported: no lines between 25 Jan and 2 Mar.")
    );
    assert_eq!(account(&overview, "Private").note, None);
    assert_eq!(account(&overview, "Business").note, None);
}

#[test]
fn balances_that_do_not_connect_are_a_note() {
    let (dir, db) = open_with_accounts();
    import_statement(&db, dir.path(), &demo_month(9, 2026, 9, 141_230));
    import_statement(&db, dir.path(), &demo_month(10, 2026, 10, 100_000));

    let overview = overview(&db);

    assert_eq!(
        account(&overview, "Private").note.as_deref(),
        Some("The balances of Nr. 009/2026 and Nr. 010/2026 don't connect.")
    );
}

#[test]
fn an_early_date_leaves_the_months_after_it_later_even_before_the_first_statement() {
    let (_dir, db) = open_with_accounts();

    let early = coverage(
        &db,
        day(2026, 2, 3),
        "",
        DateOrder::DayFirst,
        BEHIND_AFTER_DAYS,
    )
    .unwrap();

    let labels: Vec<&str> = early.months.iter().map(|m| m.label.as_str()).collect();
    assert_eq!(labels.len(), 12);
    assert_eq!(labels[0], "Jan");
    assert_eq!(early.today, "2026-02-03");
    for account in &early.accounts {
        assert_eq!(count(account, DayState::Pending), 34, "{}", account.name);
        assert_eq!(count(account, DayState::Later), 331, "{}", account.name);
    }
}

fn overview_of_year(db: &Db, year: i32) -> Coverage {
    year_coverage(
        db,
        today(),
        year,
        "",
        DateOrder::DayFirst,
        BEHIND_AFTER_DAYS,
    )
    .unwrap()
}

#[test]
fn the_overview_names_the_year_it_shows() {
    let (_dir, db) = seeded();

    assert_eq!(overview(&db).year, 2026);
    for year in [2019, 2025, 2027] {
        assert_eq!(overview_of_year(&db, year).year, year, "{year}");
    }
}

#[test]
fn the_overview_lists_this_year_and_every_year_with_data_oldest_first() {
    let (dir, db) = open_with_accounts();
    assert_eq!(overview(&db).years, [2026]);

    let december = demo_month(12, 2025, 12, 141_230);
    import_statement(&db, dir.path(), &december);
    import_statement(
        &db,
        dir.path(),
        &demo_month(1, 2026, 1, december.new_balance()),
    );

    assert_eq!(overview(&db).years, [2025, 2026]);
    assert_eq!(overview_of_year(&db, 2025).years, [2025, 2026]);
}

#[test]
fn an_earlier_year_shows_its_months_with_the_coverage_of_its_statements() {
    let (dir, db) = open_with_accounts();
    let september = demo_month(9, 2025, 9, 141_230);
    import_statement(&db, dir.path(), &september);
    import_statement(
        &db,
        dir.path(),
        &demo_month(10, 2025, 10, september.new_balance()),
    );

    let overview = overview_of_year(&db, 2025);
    let private = account(&overview, "Private");

    assert_eq!(at(private, "2025-01-01").state, DayState::Missing);
    assert_eq!(at(private, "2025-08-31").state, DayState::Missing);
    assert_eq!(at(private, "2025-09-01").state, DayState::Waiting);
    assert_eq!(at(private, "2025-09-25").state, DayState::Done);
    assert_eq!(
        at(private, "2025-09-25").tip,
        "Thu, 25 Sep 2025 · no lines · Nr. 010/2025"
    );
    assert_eq!(at(private, "2025-12-31").state, DayState::Pending);
    assert_eq!(
        at(private, "2025-12-31").tip,
        "Wed, 31 Dec 2025 · not imported yet"
    );
}

#[test]
fn days_after_today_are_later_with_a_tip_saying_so() {
    let (_dir, db) = seeded();

    let next_year = overview_of_year(&db, 2027);

    for account in &next_year.accounts {
        assert_eq!(count(account, DayState::Later), 365, "{}", account.name);
        assert_eq!(
            account.days[0].tip, "Fri, 1 Jan 2027 · still ahead",
            "{}",
            account.name
        );
        assert_eq!(
            account.days[364].tip, "Fri, 31 Dec 2027 · still ahead",
            "{}",
            account.name
        );
    }
}

#[test]
fn a_year_before_any_statement_is_all_outside_with_no_tips() {
    let (_dir, db) = seeded();

    let long_ago = overview_of_year(&db, 2024);

    for account in &long_ago.accounts {
        assert_eq!(count(account, DayState::Outside), 366, "{}", account.name);
        assert!(
            account.days.iter().all(|d| d.tip.is_empty()),
            "{}",
            account.name
        );
    }
}

#[test]
fn the_account_state_is_the_same_whichever_year_shows() {
    let (_dir, db) = seeded();
    let now = overview(&db);

    for year in [2024, 2025, 2027] {
        let other = overview_of_year(&db, year);

        for (a, b) in now.accounts.iter().zip(&other.accounts) {
            assert_eq!(a.name, b.name, "{year}");
            assert_eq!(a.last, b.last, "{} {year}", a.name);
            assert_eq!(a.state, b.state, "{} {year}", a.name);
            assert_eq!(a.state_label, b.state_label, "{} {year}", a.name);
            assert_eq!(a.to_review, b.to_review, "{} {year}", a.name);
            assert_eq!(a.note, b.note, "{} {year}", a.name);
        }
    }
}

#[test]
fn a_query_keeps_the_accounts_whose_name_contains_it_ignoring_case() {
    let (_dir, db) = seeded();

    for (query, expected) in [
        ("", vec!["Private", "Household", "Business"]),
        ("hOUSE", vec!["Household"]),
        ("  i", vec!["Private", "Business"]),
        ("savings", vec![]),
    ] {
        let filtered =
            coverage(&db, today(), query, DateOrder::DayFirst, BEHIND_AFTER_DAYS).unwrap();

        let names: Vec<&str> = filtered.accounts.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, expected, "{query:?}");
        assert_eq!(filtered.months.len(), 12, "{query:?}");
    }
}

fn filtered(db: &Db, query: &str) -> Coverage {
    coverage(db, today(), query, DateOrder::DayFirst, BEHIND_AFTER_DAYS).unwrap()
}

#[test]
fn a_query_ignores_accents_in_the_account_name() {
    let (_dir, db) = seeded();
    crate::accounts::edit(
        &db,
        "demo-account-2",
        crate::accounts::AccountEdit {
            name: "Küche Café".into(),
            bank: "Example Sparkasse".into(),
            own: true,
            statement_name: None,
            opened_on: None,
            closed_on: None,
        },
    )
    .unwrap();

    for query in ["kuche cafe", "KÜCHE", "cafe"] {
        let names: Vec<String> = filtered(&db, query)
            .accounts
            .into_iter()
            .map(|a| a.name)
            .collect();

        assert_eq!(names, ["Küche Café"], "{query}");
    }
}

#[test]
fn the_to_review_total_counts_every_account_whatever_the_filter_keeps() {
    let (_dir, db) = seeded();

    for (query, shown) in [
        ("", vec!["Private", "Household", "Business"]),
        ("household", vec!["Household"]),
        ("business", vec!["Business"]),
        ("nothing like it", vec![]),
    ] {
        let view = filtered(&db, query);

        let names: Vec<&str> = view.accounts.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, shown, "{query:?}");
        assert_eq!(view.to_review, 13, "{query:?}");
    }
}

#[test]
fn an_accounts_letter_and_tone_stay_when_the_filter_hides_the_accounts_before_it() {
    let (_dir, db) = seeded();

    let all = overview(&db);
    let only_business = filtered(&db, "business");

    let tile = |a: &AccountCoverage| (a.letter.clone(), a.tone);
    let tiles =
        |view: &Coverage| -> Vec<(String, i64)> { view.accounts.iter().map(tile).collect() };
    assert_eq!(
        tiles(&all),
        [
            ("P".to_string(), 0),
            ("H".to_string(), 1),
            ("B".to_string(), 2)
        ]
    );
    assert_eq!(tiles(&only_business), [("B".to_string(), 2)]);
}

#[test]
fn an_account_tile_travels_as_letter_and_tone() {
    let (_dir, db) = seeded();

    let value = serde_json::to_value(account(&overview(&db), "Household")).unwrap();

    assert_eq!(value["letter"], "H");
    assert_eq!(value["tone"], 1);
    assert_eq!(value["toReview"], 0);
    assert_eq!(serde_json::to_value(overview(&db)).unwrap()["toReview"], 13);
}

#[test]
fn the_last_day_follows_the_date_order() {
    let (_dir, db) = seeded();

    let month_first = coverage(&db, today(), "", DateOrder::MonthFirst, BEHIND_AFTER_DAYS).unwrap();

    assert_eq!(
        account(&month_first, "Private").last,
        "Nr. 011 · until Nov 10"
    );
}
