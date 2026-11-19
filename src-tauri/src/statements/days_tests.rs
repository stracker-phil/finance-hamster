use std::collections::HashMap;

use chrono::NaiveDate;

use super::days::{DayCover, DayLines, DayState, column, days, lead, lines_by_day};
use super::import_tests::{october, open_with_accounts};
use super::store::StatementRow;
use super::view_tests::{day, import_statement};
use crate::accounts::AccountRow;
use crate::date::DateOrder;
use crate::db::Source;
use crate::rules::store::Action;
use crate::rules::{RuleForm, save};
use crate::settings::Language;

fn today() -> NaiveDate {
    day(2026, 11, 13)
}

fn account(opened_on: Option<&str>, closed_on: Option<&str>) -> AccountRow {
    AccountRow {
        id: "account-1".into(),
        name: "Private".into(),
        bank: "Example Sparkasse".into(),
        iban: "AT241999900000000001".into(),
        own: true,
        created_at: 0,
        statement_name: None,
        opened_on: opened_on.map(Into::into),
        closed_on: closed_on.map(Into::into),
    }
}

fn statement(number: u32, year: i32, from: NaiveDate, to: NaiveDate) -> StatementRow {
    StatementRow {
        id: format!("statement-{number}-{year}"),
        account_id: "account-1".into(),
        number,
        year,
        from_date: crate::date::iso(from),
        to_date: crate::date::iso(to),
        old_balance: 0,
        credits: 0,
        debits: 0,
        new_balance: 0,
        layout: "example".into(),
        file_hash: format!("hash-{number}-{year}"),
        file: format!("statements/{year}/private-{number:03}.pdf"),
        pages: 1,
        imported_at: 0,
    }
}

/// Statement Nr. 011/2026, November 2 to 10.
fn november() -> StatementRow {
    statement(11, 2026, day(2026, 11, 2), day(2026, 11, 10))
}

fn lines(entries: &[(NaiveDate, u32, u32)]) -> HashMap<NaiveDate, DayLines> {
    entries
        .iter()
        .map(|(d, total, waiting)| {
            (
                *d,
                DayLines {
                    total: *total,
                    waiting: *waiting,
                },
            )
        })
        .collect()
}

fn run(
    account: &AccountRow,
    statements: &[StatementRow],
    lines: &HashMap<NaiveDate, DayLines>,
    year: i32,
) -> Vec<DayCover> {
    days(
        account,
        statements,
        lines,
        year,
        today(),
        DateOrder::DayFirst,
    )
}

fn on<'a>(covers: &'a [DayCover], iso: &str) -> &'a DayCover {
    covers
        .iter()
        .find(|d| d.date == iso)
        .unwrap_or_else(|| panic!("no day {iso}"))
}

fn state_on(covers: &[DayCover], iso: &str) -> DayState {
    on(covers, iso).state
}

#[test]
fn a_year_has_a_box_for_every_day_from_january_first_to_december_thirty_first() {
    for (year, length) in [(2026, 365), (2024, 366), (2027, 365)] {
        let covers = run(&account(None, None), &[], &HashMap::new(), year);

        assert_eq!(covers.len(), length, "{year}");
        assert_eq!(covers[0].date, format!("{year}-01-01"));
        assert_eq!(covers[length - 1].date, format!("{year}-12-31"));
    }
}

#[test]
fn day_states_travel_as_snake_case_words() {
    for (state, word) in [
        (DayState::Done, "done"),
        (DayState::Waiting, "waiting"),
        (DayState::Missing, "missing"),
        (DayState::Pending, "pending"),
        (DayState::Later, "later"),
        (DayState::Outside, "outside"),
    ] {
        assert_eq!(serde_json::to_value(state).unwrap(), word, "{word}");
    }
}

#[test]
fn a_day_travels_as_date_state_level_and_tip() {
    let covers = run(
        &account(None, None),
        &[november()],
        &lines(&[(day(2026, 11, 6), 3, 0)]),
        2026,
    );

    assert_eq!(
        serde_json::to_value(on(&covers, "2026-11-06")).unwrap(),
        serde_json::json!({
            "date": "2026-11-06",
            "state": "done",
            "level": 2,
            "tip": "Fri, 6 Nov 2026 · 3 lines · Nr. 011/2026"
        })
    );
}

#[test]
fn a_covered_day_with_every_line_decided_is_done_and_names_its_statement() {
    let covers = run(
        &account(None, None),
        &[november()],
        &lines(&[(day(2026, 11, 6), 3, 0), (day(2026, 11, 9), 1, 0)]),
        2026,
    );

    let busy = on(&covers, "2026-11-06");
    assert_eq!(busy.state, DayState::Done);
    assert_eq!(busy.tip, "Fri, 6 Nov 2026 · 3 lines · Nr. 011/2026");
    let single = on(&covers, "2026-11-09");
    assert_eq!(single.state, DayState::Done);
    assert_eq!(single.tip, "Mon, 9 Nov 2026 · 1 line · Nr. 011/2026");
}

#[test]
fn a_covered_day_with_an_undecided_line_is_waiting_and_counts_them() {
    let covers = run(
        &account(None, None),
        &[november()],
        &lines(&[(day(2026, 11, 5), 2, 1), (day(2026, 11, 9), 1, 1)]),
        2026,
    );

    let two = on(&covers, "2026-11-05");
    assert_eq!(two.state, DayState::Waiting);
    assert_eq!(
        two.tip,
        "Thu, 5 Nov 2026 · 2 lines, 1 waiting · Nr. 011/2026"
    );
    let one = on(&covers, "2026-11-09");
    assert_eq!(one.state, DayState::Waiting);
    assert_eq!(
        one.tip,
        "Mon, 9 Nov 2026 · 1 line, 1 waiting · Nr. 011/2026"
    );
}

#[test]
fn a_covered_day_without_lines_is_done_with_level_zero() {
    let covers = run(&account(None, None), &[november()], &HashMap::new(), 2026);

    let quiet = on(&covers, "2026-11-07");
    assert_eq!(quiet.state, DayState::Done);
    assert_eq!(quiet.level, 0);
    assert_eq!(quiet.tip, "Sat, 7 Nov 2026 · no lines · Nr. 011/2026");
}

#[test]
fn a_statements_first_and_last_day_are_covered() {
    let covers = run(&account(None, None), &[november()], &HashMap::new(), 2026);

    assert_eq!(state_on(&covers, "2026-11-02"), DayState::Done);
    assert_eq!(state_on(&covers, "2026-11-10"), DayState::Done);
}

#[test]
fn the_level_follows_a_fixed_scale_of_the_days_line_count() {
    for (total, level) in [(0, 0), (1, 1), (2, 2), (3, 2), (4, 3), (5, 3), (40, 3)] {
        let covers = run(
            &account(None, None),
            &[november()],
            &lines(&[(day(2026, 11, 5), total, 0)]),
            2026,
        );

        assert_eq!(on(&covers, "2026-11-05").level, level, "{total} lines");
    }
}

#[test]
fn the_level_does_not_depend_on_how_many_lines_wait() {
    let covers = run(
        &account(None, None),
        &[november()],
        &lines(&[(day(2026, 11, 5), 4, 4)]),
        2026,
    );

    assert_eq!(on(&covers, "2026-11-05").level, 3);
}

#[test]
fn an_uncovered_day_before_the_newest_statement_is_missing() {
    let covers = run(&account(None, None), &[november()], &HashMap::new(), 2026);

    let missing = on(&covers, "2026-11-01");
    assert_eq!(missing.state, DayState::Missing);
    assert_eq!(missing.level, 0);
    assert_eq!(
        missing.tip,
        "Sun, 1 Nov 2026 · no statement covers this day"
    );
    assert_eq!(state_on(&covers, "2026-01-01"), DayState::Missing);
}

#[test]
fn an_uncovered_day_after_the_newest_statement_up_to_today_is_pending() {
    let covers = run(&account(None, None), &[november()], &HashMap::new(), 2026);

    for iso in ["2026-11-11", "2026-11-12", "2026-11-13"] {
        assert_eq!(state_on(&covers, iso), DayState::Pending, "{iso}");
    }
    assert_eq!(
        on(&covers, "2026-11-12").tip,
        "Thu, 12 Nov 2026 · not imported yet"
    );
}

#[test]
fn the_days_after_today_are_later() {
    let covers = run(&account(None, None), &[november()], &HashMap::new(), 2026);

    let later = on(&covers, "2026-11-14");
    assert_eq!(later.state, DayState::Later);
    assert_eq!(later.tip, "Sat, 14 Nov 2026 · still ahead");
    assert_eq!(state_on(&covers, "2026-12-31"), DayState::Later);
}

#[test]
fn a_day_ahead_stays_later_even_when_a_statement_range_reaches_it() {
    let early = statement(11, 2026, day(2026, 11, 2), day(2026, 11, 20));

    let covers = run(&account(None, None), &[early], &HashMap::new(), 2026);

    assert_eq!(state_on(&covers, "2026-11-13"), DayState::Done);
    assert_eq!(state_on(&covers, "2026-11-14"), DayState::Later);
}

#[test]
fn missing_and_pending_are_told_apart_by_the_newest_statement() {
    let january = statement(2, 2026, day(2026, 1, 5), day(2026, 1, 20));
    let march = statement(4, 2026, day(2026, 3, 3), day(2026, 3, 20));

    let covers = run(
        &account(None, None),
        &[january, march],
        &HashMap::new(),
        2026,
    );

    for (iso, state) in [
        ("2026-01-04", DayState::Missing),
        ("2026-01-05", DayState::Done),
        ("2026-01-20", DayState::Done),
        ("2026-01-21", DayState::Missing),
        ("2026-03-02", DayState::Missing),
        ("2026-03-03", DayState::Done),
        ("2026-03-20", DayState::Done),
        ("2026-03-21", DayState::Pending),
    ] {
        assert_eq!(state_on(&covers, iso), state, "{iso}");
    }
}

#[test]
fn a_statement_directly_after_another_covers_the_quiet_days_between_them() {
    let september = statement(9, 2026, day(2026, 9, 1), day(2026, 9, 21));
    let october = statement(10, 2026, day(2026, 10, 1), day(2026, 10, 21));

    let covers = run(
        &account(None, None),
        &[october, september],
        &HashMap::new(),
        2026,
    );

    assert_eq!(
        on(&covers, "2026-09-21").tip,
        "Mon, 21 Sep 2026 · no lines · Nr. 009/2026"
    );
    for iso in ["2026-09-22", "2026-09-30"] {
        assert_eq!(state_on(&covers, iso), DayState::Done, "{iso}");
        assert!(on(&covers, iso).tip.ends_with("Nr. 010/2026"), "{iso}");
    }
}

#[test]
fn quiet_days_are_not_bridged_across_a_missing_statement_number() {
    let september = statement(9, 2026, day(2026, 9, 1), day(2026, 9, 21));
    let october = statement(11, 2026, day(2026, 10, 1), day(2026, 10, 21));

    let covers = run(
        &account(None, None),
        &[september, october],
        &HashMap::new(),
        2026,
    );

    for iso in ["2026-09-22", "2026-09-30"] {
        assert_eq!(state_on(&covers, iso), DayState::Missing, "{iso}");
    }
}

#[test]
fn the_first_statement_of_a_new_year_bridges_the_turn_of_the_year() {
    let december = statement(12, 2025, day(2025, 12, 1), day(2025, 12, 21));
    let january = statement(1, 2026, day(2026, 1, 3), day(2026, 1, 21));

    let in_2025 = run(
        &account(None, None),
        &[december.clone(), january.clone()],
        &HashMap::new(),
        2025,
    );
    let in_2026 = run(
        &account(None, None),
        &[december, january],
        &HashMap::new(),
        2026,
    );

    assert_eq!(
        on(&in_2025, "2025-12-31").tip,
        "Wed, 31 Dec 2025 · no lines · Nr. 001/2026"
    );
    assert_eq!(state_on(&in_2026, "2026-01-01"), DayState::Done);
    assert_eq!(state_on(&in_2026, "2026-01-02"), DayState::Done);
}

#[test]
fn a_years_first_statement_covers_january_first_even_when_its_bookings_start_later() {
    let first = statement(1, 2026, day(2026, 1, 2), day(2026, 1, 21));

    let covers = run(&account(None, None), &[first], &HashMap::new(), 2026);

    let january_first = on(&covers, "2026-01-01");
    assert_eq!(january_first.state, DayState::Done);
    assert_eq!(january_first.level, 0);
    assert_eq!(
        january_first.tip,
        "Thu, 1 Jan 2026 · no lines · Nr. 001/2026"
    );
}

#[test]
fn a_years_first_statement_covers_the_days_back_to_january_first_without_the_year_before() {
    let first = statement(1, 2026, day(2026, 1, 5), day(2026, 1, 21));

    let covers = run(&account(None, None), &[first], &HashMap::new(), 2026);

    for iso in ["2026-01-01", "2026-01-02", "2026-01-03", "2026-01-04"] {
        assert_eq!(state_on(&covers, iso), DayState::Done, "{iso}");
        assert!(on(&covers, iso).tip.ends_with("Nr. 001/2026"), "{iso}");
    }
}

#[test]
fn a_later_statement_number_does_not_cover_the_days_back_to_january_first() {
    let second = statement(2, 2026, day(2026, 1, 5), day(2026, 1, 21));

    let covers = run(
        &account(Some("2026-01-01"), None),
        &[second],
        &HashMap::new(),
        2026,
    );

    for iso in ["2026-01-01", "2026-01-02", "2026-01-03", "2026-01-04"] {
        assert_eq!(state_on(&covers, iso), DayState::Missing, "{iso}");
    }
    assert_eq!(state_on(&covers, "2026-01-05"), DayState::Done);
}

#[test]
fn a_years_first_statement_starting_in_the_year_before_keeps_its_earlier_start() {
    let first = statement(1, 2026, day(2025, 3, 22), day(2026, 4, 27));
    let account = account(Some("2025-01-01"), None);

    let in_2025 = run(&account, &[first.clone()], &HashMap::new(), 2025);
    let in_2026 = run(&account, &[first], &HashMap::new(), 2026);

    assert_eq!(state_on(&in_2025, "2025-03-21"), DayState::Missing);
    assert_eq!(state_on(&in_2025, "2025-03-22"), DayState::Done);
    assert_eq!(state_on(&in_2026, "2026-01-01"), DayState::Done);
    assert!(on(&in_2026, "2026-01-01").tip.ends_with("Nr. 001/2026"));
}

#[test]
fn without_an_opening_day_the_first_statements_year_begins_on_january_first() {
    let december = statement(12, 2025, day(2025, 12, 1), day(2025, 12, 31));

    let in_2025 = run(
        &account(None, None),
        &[december.clone()],
        &HashMap::new(),
        2025,
    );
    let in_2024 = run(&account(None, None), &[december], &HashMap::new(), 2024);

    assert_eq!(state_on(&in_2025, "2025-01-01"), DayState::Missing);
    assert!(in_2024.iter().all(|d| d.state == DayState::Outside));
}

#[test]
fn an_opening_day_overrides_the_default_start() {
    let covers = run(
        &account(Some("2026-11-03"), None),
        &[november()],
        &HashMap::new(),
        2026,
    );

    let before = on(&covers, "2026-11-02");
    assert_eq!(before.state, DayState::Outside);
    assert_eq!(before.tip, "");
    assert_eq!(before.level, 0);
    assert_eq!(state_on(&covers, "2026-01-01"), DayState::Outside);
    assert_eq!(state_on(&covers, "2026-11-03"), DayState::Done);
}

#[test]
fn an_opening_day_before_the_first_statement_leaves_the_days_between_missing() {
    let covers = run(
        &account(Some("2026-10-25"), None),
        &[november()],
        &HashMap::new(),
        2026,
    );

    assert_eq!(state_on(&covers, "2026-10-24"), DayState::Outside);
    assert_eq!(state_on(&covers, "2026-10-25"), DayState::Missing);
    assert_eq!(state_on(&covers, "2026-11-01"), DayState::Missing);
}

#[test]
fn days_after_the_closing_day_are_outside_whatever_else_they_would_be() {
    let covers = run(
        &account(None, Some("2026-11-08")),
        &[november()],
        &HashMap::new(),
        2026,
    );

    for (iso, state) in [
        ("2026-11-08", DayState::Done),
        ("2026-11-09", DayState::Outside),
        ("2026-11-12", DayState::Outside),
        ("2026-11-14", DayState::Outside),
        ("2026-12-31", DayState::Outside),
    ] {
        assert_eq!(state_on(&covers, iso), state, "{iso}");
    }
    assert_eq!(on(&covers, "2026-11-09").tip, "");
}

#[test]
fn an_account_open_for_a_single_day_has_only_that_day_in_the_grid() {
    let covers = run(
        &account(Some("2026-11-05"), Some("2026-11-05")),
        &[november()],
        &HashMap::new(),
        2026,
    );

    let inside: Vec<&str> = covers
        .iter()
        .filter(|d| d.state != DayState::Outside)
        .map(|d| d.date.as_str())
        .collect();
    assert_eq!(inside, ["2026-11-05"]);
}

#[test]
fn an_account_without_statements_is_pending_up_to_today_and_later_after() {
    let covers = run(&account(None, None), &[], &HashMap::new(), 2026);

    assert_eq!(state_on(&covers, "2026-01-01"), DayState::Pending);
    assert_eq!(state_on(&covers, "2026-11-13"), DayState::Pending);
    assert_eq!(state_on(&covers, "2026-11-14"), DayState::Later);
}

#[test]
fn an_account_without_statements_and_with_an_opening_day_starts_pending_there() {
    let covers = run(
        &account(Some("2026-11-01"), None),
        &[],
        &HashMap::new(),
        2026,
    );

    assert_eq!(state_on(&covers, "2026-10-31"), DayState::Outside);
    assert_eq!(state_on(&covers, "2026-11-01"), DayState::Pending);
}

#[test]
fn a_year_after_today_is_all_later() {
    let covers = run(&account(None, None), &[november()], &HashMap::new(), 2027);

    assert!(covers.iter().all(|d| d.state == DayState::Later));
    assert_eq!(covers[0].tip, "Fri, 1 Jan 2027 · still ahead");
}

#[test]
fn tips_follow_the_date_order() {
    let covers = days(
        &account(None, None),
        &[november()],
        &HashMap::new(),
        2026,
        today(),
        DateOrder::MonthFirst,
    );

    assert_eq!(
        on(&covers, "2026-11-07").tip,
        "Sat, Nov 7, 2026 · no lines · Nr. 011/2026"
    );
}

#[test]
fn tips_are_german_in_the_german_interface() {
    let covers = crate::i18n::with_lang(Language::De, || {
        run(
            &account(None, None),
            &[november()],
            &lines(&[(day(2026, 11, 5), 2, 1), (day(2026, 11, 6), 1, 0)]),
            2026,
        )
    });

    let tips: Vec<&str> = [
        "2026-11-01",
        "2026-11-05",
        "2026-11-06",
        "2026-11-07",
        "2026-11-12",
        "2026-11-14",
    ]
    .iter()
    .map(|iso| on(&covers, iso).tip.as_str())
    .collect();
    assert_eq!(
        tips,
        [
            "So., 1. Nov. 2026 · kein Kontoauszug deckt diesen Tag ab",
            "Do., 5. Nov. 2026 · 2 Buchungen, 1 offen · Nr. 011/2026",
            "Fr., 6. Nov. 2026 · 1 Buchung · Nr. 011/2026",
            "Sa., 7. Nov. 2026 · keine Buchungen · Nr. 011/2026",
            "Do., 12. Nov. 2026 · noch nicht importiert",
            "Sa., 14. Nov. 2026 · steht noch bevor",
        ]
    );
}

#[test]
fn the_empty_slots_before_january_first_follow_its_weekday_monday_first() {
    for (year, slots) in [
        (2021, 4),
        (2023, 6),
        (2024, 0),
        (2025, 2),
        (2026, 3),
        (2027, 4),
    ] {
        assert_eq!(lead(year), slots, "{year}");
    }
}

#[test]
fn a_day_falls_in_the_week_column_counted_from_the_first_slot() {
    for (date, expected) in [
        (day(2026, 1, 1), 0),
        (day(2026, 1, 4), 0),
        (day(2026, 1, 5), 1),
        (day(2026, 2, 1), 4),
        (day(2026, 11, 13), 45),
        (day(2026, 12, 31), 52),
        (day(2024, 1, 7), 0),
        (day(2024, 1, 8), 1),
        (day(2024, 12, 31), 52),
        (day(2025, 12, 31), 52),
    ] {
        assert_eq!(column(date), expected, "{date}");
    }
}

#[test]
fn lines_are_counted_by_value_date_with_the_undecided_ones_as_waiting() {
    let (dir, db) = open_with_accounts();
    import_statement(&db, dir.path(), &october());

    let counted = db.read(|c| lines_by_day(c, "account-1", 2026)).unwrap();

    let expected: HashMap<NaiveDate, DayLines> = [1, 3, 5, 7, 10, 14, 21]
        .into_iter()
        .map(|d| {
            (
                day(2026, 10, d),
                DayLines {
                    total: 1,
                    waiting: 1,
                },
            )
        })
        .collect();
    assert_eq!(counted, expected);
}

#[test]
fn lines_decided_by_a_rule_are_not_waiting() {
    let (dir, db) = open_with_accounts();
    let form = RuleForm {
        contains: vec![],
        amount: None,
        tolerance: None,
        account_id: Some("account-1".into()),
        own_counterparty: false,
        action: Action::Ignore,
        item_key: None,
    };
    save(&db, None, &form, 0, Source::Ui).unwrap();
    import_statement(&db, dir.path(), &october());

    let counted = db.read(|c| lines_by_day(c, "account-1", 2026)).unwrap();

    assert_eq!(counted.len(), 7);
    assert!(counted.values().all(|l| l.total == 1 && l.waiting == 0));
}

#[test]
fn lines_of_other_years_and_other_accounts_are_left_out() {
    let (dir, db) = open_with_accounts();
    import_statement(&db, dir.path(), &october());

    let other_year = db.read(|c| lines_by_day(c, "account-1", 2025)).unwrap();
    let other_account = db.read(|c| lines_by_day(c, "account-2", 2026)).unwrap();

    assert!(other_year.is_empty());
    assert!(other_account.is_empty());
}
