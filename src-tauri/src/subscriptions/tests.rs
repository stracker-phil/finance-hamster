use std::collections::HashMap;

use chrono::NaiveDate;
use serde_json::json;

use super::Book;
use super::detail::{ChargeView, PlanView, TimelineMonth, detail};
use super::edit::{self, PlanForm, SubscriptionForm};
use super::matcher::{Matchers, charged_in, plan_on};
use super::notes::NotePiece;
use super::schedule::Running;
use super::sheet::{MatchCount, blank, interval_of, match_count, plan_ends, prefill};
use super::store::{self, Interval, PlanRow, Reminder, SubscriptionRow};
use super::view::{
    EndedRowView, Format, SubscriptionGroup, SubscriptionRowView, subscriptions as page,
};
use crate::accounts;
use crate::date::DateOrder;
use crate::db::{Db, Source, Written};
use crate::error::{AppError, AppResult};
use crate::review;
use crate::rules::store::{self as rules_store, Action, DecisionRow};
use crate::rules::{self, RuleForm};
use crate::settings::NumberFormat;
use crate::statements::import_tests::set_year_state;
use crate::statements::store::{self as statements, TransactionRow};
use crate::taxyears::YearState;
use crate::test_support::statements::{Statement, demo_month};
use crate::test_support::subscriptions::{
    NOW, add, day, form, imported, insert_rows, plan_row, subscription_row, today,
};
use crate::tile::letter;

fn fmt() -> Format {
    Format {
        number: NumberFormat::DotDecimal,
        order: DateOrder::DayFirst,
    }
}

fn month(number: u32) -> Statement {
    demo_month(number, 2026, number, 141_230)
}

fn streamflix() -> SubscriptionForm {
    form("Streamflix", "STREAMFLIX", "12.99")
}

fn line(id: &str, date: &str, cents: i64, text: &str) -> TransactionRow {
    TransactionRow {
        id: id.into(),
        statement_id: "statement-1".into(),
        account_id: "account-1".into(),
        page: 1,
        row: 1,
        value_date: date.into(),
        cents,
        text: text.into(),
        extra: "[]".into(),
        counterparty: None,
        counterparty_iban: None,
        card_kind: None,
        card_date: None,
        card_time: None,
        merchant: None,
        original_cents: None,
        original_currency: None,
        fx_fee: None,
        fx_rate: None,
        fx_date: None,
        transfer: false,
    }
}

fn foreign(mut line: TransactionRow, cents: i64, currency: &str) -> TransactionRow {
    line.original_cents = Some(cents);
    line.original_currency = Some(currency.into());
    line
}

fn plan_with(plan: PlanRow, interval: Interval, currency: &str) -> PlanRow {
    PlanRow {
        interval,
        currency: currency.into(),
        ..plan
    }
}

fn matchers(sub: SubscriptionRow, plans: Vec<PlanRow>) -> Matchers {
    Matchers::new(vec![sub], plans)
}

fn decision_of(matchers: &Matchers, t: &TransactionRow) -> Option<DecisionRow> {
    matchers
        .assign(std::slice::from_ref(t), &[], |_| true)
        .decide(t, 7)
}

#[derive(Debug, PartialEq)]
enum Verdict {
    Booked,
    Asked,
    Nothing,
}

fn verdicts(matchers: &Matchers, lines: &[TransactionRow], taken: &[(&str, &str)]) -> Vec<Verdict> {
    let taken: Vec<(String, String)> = taken
        .iter()
        .map(|(sub, line)| (sub.to_string(), line.to_string()))
        .collect();
    let assignment = matchers.assign(lines, &taken, |_| true);
    lines
        .iter()
        .map(|l| {
            if assignment.charge_of(&l.id).is_some() {
                Verdict::Booked
            } else if assignment.asks_about(&l.id).is_some() {
                Verdict::Asked
            } else {
                Verdict::Nothing
            }
        })
        .collect()
}

fn plan_interval(interval: Interval) -> PlanRow {
    plan_with(
        plan_row("p", "sub-1", 1_000, "2026-01-01", None),
        interval,
        "EUR",
    )
}

fn streamflix_matchers(exact_only: bool, plan: PlanRow) -> Matchers {
    matchers(
        SubscriptionRow {
            exact_only,
            ..subscription_row("sub-1", "Streamflix", "STREAMFLIX")
        },
        vec![plan],
    )
}

fn all_lines(db: &Db) -> Vec<TransactionRow> {
    db.read(statements::all_transactions).unwrap()
}

fn decisions(db: &Db) -> HashMap<String, DecisionRow> {
    db.read(rules_store::decisions).unwrap()
}

fn rows(db: &Db) -> (Vec<SubscriptionRow>, Vec<PlanRow>) {
    (
        db.read(store::subscriptions).unwrap(),
        db.read(store::plans).unwrap(),
    )
}

/// The value dates of the lines decided as charges of the subscription, oldest first.
fn linked_dates(db: &Db, id: &str) -> Vec<String> {
    let decided = decisions(db);
    let mut dates: Vec<String> = all_lines(db)
        .into_iter()
        .filter(|l| {
            decided
                .get(&l.id)
                .is_some_and(|d| d.subscription_id.as_deref() == Some(id))
        })
        .map(|l| l.value_date)
        .collect();
    dates.sort();
    dates
}

fn line_dated(db: &Db, date: &str, needle: &str) -> TransactionRow {
    all_lines(db)
        .into_iter()
        .find(|l| l.value_date == date && format!("{} {}", l.text, l.extra).contains(needle))
        .unwrap_or_else(|| panic!("no line {needle} on {date}"))
}

fn field_of(result: AppResult<Written>) -> String {
    match result {
        Err(AppError::InvalidField { field, .. }) => field,
        other => panic!("expected an invalid field, got {other:?}"),
    }
}

fn book(db: &Db) -> Book {
    db.read(Book::load).unwrap()
}

fn plan_form(name: &str, amount: &str, start: &str) -> PlanForm {
    PlanForm {
        name: name.into(),
        amount: amount.into(),
        currency: "EUR".into(),
        interval: Interval::Monthly,
        start: start.into(),
    }
}

fn detail_of(db: &Db, id: &str) -> super::detail::SubscriptionDetail {
    let accounts = db.read(accounts::rows).unwrap();
    let items = rules::items(db).unwrap();
    detail(&book(db), id, &accounts, &items, today(), &fmt()).unwrap()
}

// store

#[test]
fn a_plan_covers_the_days_from_its_start_to_its_end_and_an_open_plan_has_no_end() {
    let closed = plan_row("p", "s", 1_000, "2026-03-01", Some("2026-05-31"));
    let open = plan_row("p", "s", 1_000, "2026-03-01", None);
    for (plan, day, expected) in [
        (&closed, "2026-02-28", false),
        (&closed, "2026-03-01", true),
        (&closed, "2026-05-31", true),
        (&closed, "2026-06-01", false),
        (&open, "2026-02-28", false),
        (&open, "2026-03-01", true),
        (&open, "2099-01-01", true),
    ] {
        assert_eq!(plan.covers(day), expected, "{day}");
    }
}

#[test]
fn intervals_and_reminders_travel_as_snake_case_words_and_read_in_words() {
    for (interval, word, months, label) in [
        (Interval::Monthly, "monthly", 1, "Monthly"),
        (
            Interval::EveryTwoMonths,
            "every_two_months",
            2,
            "Every 2 Months",
        ),
        (Interval::Quarterly, "quarterly", 3, "Quarterly"),
        (Interval::Yearly, "yearly", 12, "Yearly"),
    ] {
        assert_eq!(serde_json::to_value(interval).unwrap(), word);
        assert_eq!((interval.months(), interval.label()), (months, label));
    }
    for (reminder, word, label) in [
        (Reminder::Off, "off", "Off"),
        (Reminder::OneDay, "one_day", "1 day before"),
        (Reminder::ThreeDays, "three_days", "3 days before"),
        (Reminder::OneWeek, "one_week", "1 week before"),
    ] {
        assert_eq!(serde_json::to_value(reminder).unwrap(), word);
        assert_eq!(reminder.label(), label);
    }
}

#[test]
fn subscriptions_are_read_by_name_ignoring_case_and_plans_by_start() {
    let (_dir, db) = imported(&[]);
    insert_rows(
        &db,
        &subscription_row("s-b", "beta", "BETA"),
        &[
            plan_row("p-2", "s-b", 200, "2026-06-01", None),
            plan_row("p-1", "s-b", 100, "2026-01-01", Some("2026-05-31")),
        ],
    );
    insert_rows(&db, &subscription_row("s-a", "Alpha", "ALPHA"), &[]);

    let (subscriptions, plans) = rows(&db);

    let names: Vec<&str> = subscriptions.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Alpha", "beta"]);
    let ids: Vec<&str> = plans.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["p-1", "p-2"]);
}

// matcher

#[test]
fn a_line_is_a_charge_when_its_text_contains_the_subscriptions_text_ignoring_case() {
    let sub = SubscriptionRow {
        match_text: " streamflix ".into(),
        ..subscription_row("sub-1", "Streamflix", "")
    };
    let m = matchers(sub, vec![plan_row("p", "sub-1", 1_299, "2026-01-01", None)]);

    let decision = decision_of(
        &m,
        &line("l1", "2026-10-07", -1_299, "E-COMM STREAMFLIX WIEN"),
    );

    assert_eq!(
        decision,
        Some(DecisionRow {
            id: "l1".into(),
            kind: Action::Subscription,
            item_key: None,
            subscription_id: Some("sub-1".into()),
            document_id: None,
            rule_id: Some("sub-1".into()),
            decided_at: 7,
        })
    );
    assert_eq!(
        decision_of(&m, &line("l2", "2026-10-07", -1_299, "E-COMM NETFLIX")),
        None
    );
}

#[test]
fn only_outgoing_lines_are_charges() {
    let m = matchers(
        subscription_row("sub-1", "Streamflix", "STREAMFLIX"),
        vec![plan_row("p", "sub-1", 1_299, "2026-01-01", None)],
    );

    assert_eq!(
        decision_of(&m, &line("l1", "2026-10-07", 1_299, "STREAMFLIX REFUND")),
        None
    );
    assert_eq!(
        decision_of(&m, &line("l2", "2026-10-07", 0, "STREAMFLIX")),
        None
    );
}

#[test]
fn an_empty_text_matches_nothing() {
    let m = matchers(
        subscription_row("sub-1", "Anything", "   "),
        vec![plan_row("p", "sub-1", 1_299, "2026-01-01", None)],
    );

    assert_eq!(
        decision_of(&m, &line("l1", "2026-10-07", -1_299, "ANYTHING")),
        None
    );
}

#[test]
fn a_subscription_charges_up_to_and_including_its_last_day() {
    let sub = SubscriptionRow {
        ended_on: Some("2026-09-30".into()),
        ..subscription_row("sub-1", "Streamflix", "STREAMFLIX")
    };
    let m = matchers(sub, vec![plan_row("p", "sub-1", 1_299, "2026-01-01", None)]);

    for (date, expected) in [("2026-09-30", true), ("2026-10-01", false)] {
        let found = decision_of(&m, &line("l1", date, -1_299, "STREAMFLIX")).is_some();
        assert_eq!(found, expected, "{date}");
    }
}

#[test]
fn only_the_plans_exact_amount_is_booked_and_any_other_amount_asks() {
    let m = streamflix_matchers(false, plan_interval(Interval::Monthly));

    for (cents, expected) in [
        (1_000, Verdict::Booked),
        (1_001, Verdict::Asked),
        (999, Verdict::Asked),
        (99_999, Verdict::Asked),
    ] {
        let lines = [line("l1", "2026-10-07", -cents, "STREAMFLIX")];
        assert_eq!(verdicts(&m, &lines, &[]), [expected], "{cents}");
    }
}

#[test]
fn an_exact_only_subscription_neither_books_nor_asks_about_another_amount() {
    let m = streamflix_matchers(true, plan_interval(Interval::Monthly));

    for (cents, expected) in [(1_000, Verdict::Booked), (1_001, Verdict::Nothing)] {
        let lines = [line("l1", "2026-10-07", -cents, "STREAMFLIX")];
        assert_eq!(verdicts(&m, &lines, &[]), [expected], "{cents}");
    }
}

#[test]
fn a_second_exact_charge_one_day_after_a_booked_one_is_neither_booked_nor_asked() {
    let m = streamflix_matchers(false, plan_interval(Interval::Monthly));
    let lines = [
        line("l1", "2026-10-07", -1_000, "STREAMFLIX"),
        line("l2", "2026-10-08", -1_000, "STREAMFLIX"),
    ];

    assert_eq!(
        verdicts(&m, &lines, &[]),
        [Verdict::Booked, Verdict::Nothing]
    );
}

#[test]
fn a_line_one_day_after_a_hand_linked_charge_is_not_asked_about() {
    let m = streamflix_matchers(false, plan_interval(Interval::Monthly));
    let lines = [
        line("l1", "2026-10-07", -777, "STREAMFLIX"),
        line("l2", "2026-10-08", -1_599, "STREAMFLIX"),
    ];

    let result = {
        let taken = [("sub-1".to_string(), "l1".to_string())];
        let assignment = m.assign(&lines, &taken, |t| t.id != "l1");
        (
            assignment.charge_of("l2").is_some(),
            assignment.asks_about("l2").is_some(),
        )
    };

    assert_eq!(result, (false, false));
}

#[test]
fn only_candidate_lines_are_assigned() {
    let m = streamflix_matchers(false, plan_interval(Interval::Monthly));
    let lines = [
        line("l1", "2026-09-07", -1_000, "STREAMFLIX"),
        line("l2", "2026-10-07", -1_000, "STREAMFLIX"),
    ];

    let assignment = m.assign(&lines, &[], |t| t.id == "l2");

    assert!(assignment.charge_of("l1").is_none());
    assert_eq!(
        assignment.charge_of("l2").map(|s| s.id.as_str()),
        Some("sub-1")
    );
}

#[test]
fn monthly_charges_twenty_eight_days_apart_are_both_booked() {
    let m = streamflix_matchers(false, plan_interval(Interval::Monthly));
    let lines = [
        line("l1", "2026-02-01", -1_000, "STREAMFLIX"),
        line("l2", "2026-03-01", -1_000, "STREAMFLIX"),
    ];

    assert_eq!(
        verdicts(&m, &lines, &[]),
        [Verdict::Booked, Verdict::Booked]
    );
}

#[test]
fn the_gap_between_two_charges_of_a_plan_is_twenty_days_monthly_sixty_quarterly_and_240_yearly() {
    for (interval, days, expected) in [
        (Interval::Monthly, 19, Verdict::Nothing),
        (Interval::Monthly, 20, Verdict::Booked),
        (Interval::Quarterly, 59, Verdict::Nothing),
        (Interval::Quarterly, 60, Verdict::Booked),
        (Interval::Yearly, 239, Verdict::Nothing),
        (Interval::Yearly, 240, Verdict::Booked),
    ] {
        let m = streamflix_matchers(false, plan_interval(interval));
        let first = day(2026, 1, 1);
        let second = (first + chrono::Days::new(days)).to_string();
        let lines = [
            line("l1", "2026-01-01", -1_000, "STREAMFLIX"),
            line("l2", &second, -1_000, "STREAMFLIX"),
        ];

        let result = verdicts(&m, &lines, &[]);

        assert_eq!(result[1], expected, "{interval:?} {days}");
    }
}

#[test]
fn a_plan_every_two_months_needs_forty_days_between_two_charges() {
    for (days, expected) in [(39, Verdict::Nothing), (40, Verdict::Booked)] {
        let m = streamflix_matchers(false, plan_interval(Interval::EveryTwoMonths));
        let second = (day(2026, 1, 1) + chrono::Days::new(days)).to_string();
        let lines = [
            line("l1", "2026-01-01", -1_000, "STREAMFLIX"),
            line("l2", &second, -1_000, "STREAMFLIX"),
        ];

        assert_eq!(verdicts(&m, &lines, &[])[1], expected, "{days}");
    }
}

#[test]
fn charges_about_two_months_apart_are_all_booked_to_a_plan_every_two_months() {
    let m = matchers(
        subscription_row("sub-1", "Rundfunk Demo", "RUNDFUNK DEMO"),
        vec![plan_interval(Interval::EveryTwoMonths)],
    );
    let lines = [
        line("l1", "2026-01-05", -1_000, "RUNDFUNK DEMO"),
        line("l2", "2026-03-05", -1_000, "RUNDFUNK DEMO"),
        line("l3", "2026-05-06", -1_000, "RUNDFUNK DEMO"),
    ];

    assert_eq!(
        verdicts(&m, &lines, &[]),
        [Verdict::Booked, Verdict::Booked, Verdict::Booked]
    );
}

#[test]
fn an_odd_amount_the_day_before_an_exact_charge_does_not_take_its_slot() {
    let m = streamflix_matchers(false, plan_interval(Interval::Monthly));
    let lines = [
        line("l1", "2026-10-06", -1_599, "STREAMFLIX"),
        line("l2", "2026-10-07", -1_000, "STREAMFLIX"),
    ];

    assert_eq!(
        verdicts(&m, &lines, &[]),
        [Verdict::Nothing, Verdict::Booked]
    );
}

#[test]
fn a_charge_belongs_to_the_plan_covering_its_day_else_the_last_one_started_before_else_the_first() {
    let first = plan_row("first", "s", 1_000, "2026-01-01", Some("2026-05-31"));
    let second = plan_row("second", "s", 1_200, "2026-07-01", None);
    let plans = [&first, &second];

    for (date, expected) in [
        ("2025-12-31", "first"),
        ("2026-01-01", "first"),
        ("2026-05-31", "first"),
        ("2026-06-15", "first"),
        ("2026-07-01", "second"),
        ("2027-01-01", "second"),
    ] {
        assert_eq!(
            plan_on(&plans, date).map(|p| p.id.as_str()),
            Some(expected),
            "{date}"
        );
    }
    assert_eq!(plan_on(&[], "2026-01-01"), None);
}

#[test]
fn the_amount_is_compared_with_the_plan_in_effect_on_the_line_date() {
    let m = matchers(
        subscription_row("sub-1", "Streamflix", "STREAMFLIX"),
        vec![
            plan_row("old", "sub-1", 1_000, "2026-01-01", Some("2026-05-31")),
            plan_row("new", "sub-1", 1_200, "2026-06-01", None),
        ],
    );

    for (date, cents, expected) in [
        ("2026-03-07", 1_000, true),
        ("2026-03-07", 1_200, false),
        ("2026-07-07", 1_200, true),
        ("2026-07-07", 1_000, false),
    ] {
        let found = decision_of(&m, &line("l1", date, -cents, "STREAMFLIX")).is_some();
        assert_eq!(found, expected, "{date} {cents}");
    }
}

#[test]
fn a_foreign_charge_is_compared_by_its_original_amount_in_the_plans_currency() {
    let usd = plan_with(
        plan_row("p", "sub-1", 2_400, "2026-01-01", None),
        Interval::Monthly,
        "USD",
    );
    let m = matchers(subscription_row("sub-1", "Lumen AI", "LUMEN AI"), vec![usd]);
    let charge = |original: Option<(i64, &str)>| {
        let base = line("l1", "2026-10-10", -2_248, "E-COMM LUMEN AI SAN FRANCISCO");
        match original {
            Some((cents, currency)) => foreign(base, cents, currency),
            None => base,
        }
    };

    for (original, expected) in [
        (Some((2_400, "USD")), true),
        (Some((2_500, "USD")), false),
        (Some((2_400, "GBP")), false),
        (None, false),
    ] {
        assert_eq!(
            decision_of(&m, &charge(original)).is_some(),
            expected,
            "{original:?}"
        );
    }
}

#[test]
fn a_charge_paid_in_dollars_does_not_fit_a_plan_in_euro() {
    let eur = plan_row("p", "sub-1", 1_299, "2026-01-01", None);
    let m = matchers(
        subscription_row("sub-1", "Streamflix", "STREAMFLIX"),
        vec![eur],
    );

    let found = decision_of(
        &m,
        &foreign(line("l1", "2026-10-07", -1_299, "STREAMFLIX"), 1_299, "USD"),
    );

    assert_eq!(found, None);
}

#[test]
fn the_charged_amount_has_no_sign_and_is_in_the_plans_currency_or_nothing() {
    let eur = line("l1", "2026-10-07", -1_299, "X");
    let usd = foreign(line("l2", "2026-10-07", -2_248, "X"), -2_400, "USD");
    for (t, currency, expected) in [
        (&eur, "EUR", Some(1_299)),
        (&eur, "USD", None),
        (&usd, "USD", Some(2_400)),
        (&usd, "EUR", None),
        (&usd, "GBP", None),
    ] {
        assert_eq!(charged_in(t, currency), expected, "{currency}");
    }
}

#[test]
fn a_credit_is_no_charge_in_any_currency() {
    let credit = line("l1", "2026-10-07", 1_299, "X");
    let zero = line("l2", "2026-10-07", 0, "X");
    let foreign_credit = foreign(line("l3", "2026-10-07", 2_248, "X"), 2_400, "USD");
    for (t, currency) in [
        (&credit, "EUR"),
        (&zero, "EUR"),
        (&foreign_credit, "USD"),
        (&foreign_credit, "EUR"),
    ] {
        assert_eq!(charged_in(t, currency), None, "{} {currency}", t.id);
    }
}

#[test]
fn a_refund_at_the_plans_amount_is_not_decided_and_leaves_the_periods_charge_to_the_real_debit() {
    let m = streamflix_matchers(false, plan_interval(Interval::Monthly));
    let lines = [
        line("refund", "2026-10-06", 1_000, "STREAMFLIX REFUND"),
        line("debit", "2026-10-07", -1_000, "STREAMFLIX"),
    ];

    assert_eq!(
        verdicts(&m, &lines, &[]),
        [Verdict::Nothing, Verdict::Booked]
    );
    assert_eq!(decision_of(&m, &lines[0]), None);
}

#[test]
fn a_line_with_the_text_at_another_amount_asks_about_the_subscription_and_its_plan() {
    let sub = subscription_row("sub-1", "Streamflix", "STREAMFLIX");
    let plan = plan_row("p", "sub-1", 1_299, "2026-01-01", None);
    let m = matchers(sub.clone(), vec![plan.clone()]);
    let asked = line("l1", "2026-10-07", -1_599, "STREAMFLIX");

    let assignment = m.assign(std::slice::from_ref(&asked), &[], |_| true);

    assert_eq!(assignment.asks_about("l1"), Some((&sub, &plan)));
    assert_eq!(assignment.charge_of("l1"), None);
    for (t, why) in [
        (
            line("l2", "2026-10-07", -1_299, "STREAMFLIX"),
            "amount fits",
        ),
        (line("l3", "2026-10-07", -1_599, "NETFLIX"), "text differs"),
        (line("l4", "2026-10-07", 1_599, "STREAMFLIX"), "incoming"),
    ] {
        let assignment = m.assign(std::slice::from_ref(&t), &[], |_| true);
        assert_eq!(assignment.asks_about(&t.id), None, "{why}");
    }
}

#[test]
fn a_line_is_linked_to_the_first_subscription_it_matches() {
    let a = subscription_row("sub-a", "A", "STREAM");
    let b = subscription_row("sub-b", "B", "STREAMFLIX");
    let plans = vec![
        plan_row("pa", "sub-a", 1_299, "2026-01-01", None),
        plan_row("pb", "sub-b", 1_299, "2026-01-01", None),
    ];
    let m = Matchers::new(vec![a, b], plans);

    let decision = decision_of(&m, &line("l1", "2026-10-07", -1_299, "STREAMFLIX")).unwrap();

    assert_eq!(decision.subscription_id.as_deref(), Some("sub-a"));
}

// schedule

fn next_charge(
    sub: &SubscriptionRow,
    plans: &[PlanRow],
    charges: &[TransactionRow],
) -> Option<NaiveDate> {
    Running {
        sub,
        plans: plans.iter().collect(),
        charges: charges.iter().collect(),
    }
    .next_charge(today())
}

#[test]
fn the_next_charge_is_the_last_charge_plus_the_interval() {
    let sub = subscription_row("s", "S", "S");
    let monthly = plan_row("p", "s", 1_000, "2026-01-01", None);
    let every_two_months = plan_with(monthly.clone(), Interval::EveryTwoMonths, "EUR");
    let quarterly = plan_with(monthly.clone(), Interval::Quarterly, "EUR");
    let yearly = plan_with(monthly.clone(), Interval::Yearly, "EUR");
    let charges = [
        line("l1", "2026-09-07", -1_000, "S"),
        line("l2", "2026-10-07", -1_000, "S"),
    ];

    for (plan, expected) in [
        (monthly, day(2026, 11, 7)),
        (every_two_months, day(2026, 12, 7)),
        (quarterly, day(2027, 1, 7)),
        (yearly, day(2027, 10, 7)),
    ] {
        assert_eq!(
            next_charge(&sub, std::slice::from_ref(&plan), &charges),
            Some(expected),
            "{:?}",
            plan.interval
        );
    }
}

#[test]
fn a_charge_at_the_end_of_a_long_month_is_followed_by_the_end_of_the_short_one() {
    let sub = subscription_row("s", "S", "S");
    let plan = plan_row("p", "s", 1_000, "2026-01-01", None);

    let next = next_charge(&sub, &[plan], &[line("l1", "2026-01-31", -1_000, "S")]);

    assert_eq!(next, Some(day(2026, 2, 28)));
}

#[test]
fn leap_day_and_month_end_charges_land_on_the_last_day_of_the_shorter_month() {
    let sub = subscription_row("s", "S", "S");
    let monthly = plan_row("p", "s", 1_000, "2026-01-01", None);
    let yearly = plan_with(monthly.clone(), Interval::Yearly, "EUR");

    for (plan, last_charge, expected) in [
        (yearly.clone(), "2028-02-29", day(2029, 2, 28)),
        (yearly, "2027-02-28", day(2028, 2, 28)),
        (monthly.clone(), "2028-01-31", day(2028, 2, 29)),
        (monthly, "2027-01-31", day(2027, 2, 28)),
    ] {
        assert_eq!(
            next_charge(
                &sub,
                std::slice::from_ref(&plan),
                &[line("l1", last_charge, -1_000, "S")]
            ),
            Some(expected),
            "{:?} after {last_charge}",
            plan.interval
        );
    }
}

#[test]
fn without_a_charge_the_next_one_is_the_plans_start() {
    let sub = subscription_row("s", "S", "S");

    let next = next_charge(&sub, &[plan_row("p", "s", 1_000, "2026-12-01", None)], &[]);

    assert_eq!(next, Some(day(2026, 12, 1)));
}

#[test]
fn a_plan_that_starts_after_the_expected_day_charges_first_on_its_start() {
    let sub = subscription_row("s", "S", "S");
    let plan = plan_row("p", "s", 1_000, "2026-12-01", None);

    let next = next_charge(&sub, &[plan], &[line("l1", "2026-10-07", -1_000, "S")]);

    assert_eq!(next, Some(day(2026, 12, 1)));
}

#[test]
fn an_ended_subscription_or_one_without_a_plan_has_no_next_charge() {
    let ended = SubscriptionRow {
        ended_on: Some("2026-09-30".into()),
        ..subscription_row("s", "S", "S")
    };
    let plan = plan_row("p", "s", 1_000, "2026-01-01", None);

    assert_eq!(next_charge(&ended, std::slice::from_ref(&plan), &[]), None);
    assert_eq!(
        next_charge(&subscription_row("s", "S", "S"), &[], &[]),
        None
    );
}

#[test]
fn a_subscription_without_bank_text_is_never_overdue_but_a_matched_one_is() {
    let unmatched = subscription_row("s", "S", "");
    let matched = subscription_row("s", "S", "S");
    let past_charge = line("l1", "2026-09-07", -1_000, "S");

    for (start, charges, unmatched_next, matched_next) in [
        ("2026-11-01", vec![], day(2026, 12, 1), day(2026, 11, 1)),
        ("2026-11-13", vec![], day(2026, 11, 13), day(2026, 11, 13)),
        ("2027-01-15", vec![], day(2027, 1, 15), day(2027, 1, 15)),
        (
            "2026-01-01",
            vec![past_charge],
            day(2026, 12, 7),
            day(2026, 10, 7),
        ),
    ] {
        let plan = plan_row("p", "s", 1_000, start, None);

        assert_eq!(
            next_charge(&unmatched, std::slice::from_ref(&plan), &charges),
            Some(unmatched_next),
            "unmatched from {start}"
        );
        assert_eq!(
            next_charge(&matched, std::slice::from_ref(&plan), &charges),
            Some(matched_next),
            "matched from {start}"
        );
    }
}

#[test]
fn the_next_charge_ahead_rolls_a_past_charge_forward_by_the_plans_interval() {
    let sub = subscription_row("s", "S", "S");
    let monthly = plan_row("p", "s", 1_000, "2026-01-01", None);
    let quarterly = plan_with(monthly.clone(), Interval::Quarterly, "EUR");
    let yearly = plan_with(monthly.clone(), Interval::Yearly, "EUR");

    for (plan, last_charge, expected) in [
        (monthly.clone(), "2026-10-20", day(2026, 11, 20)),
        (monthly.clone(), "2026-10-13", day(2026, 11, 13)),
        (monthly.clone(), "2026-10-11", day(2026, 12, 11)),
        (monthly.clone(), "2026-05-07", day(2026, 12, 7)),
        (quarterly, "2026-05-07", day(2027, 2, 7)),
        (yearly, "2025-10-01", day(2027, 10, 1)),
    ] {
        let charge = line("l1", last_charge, -1_000, "S");
        let running = Running {
            sub: &sub,
            plans: vec![&plan],
            charges: vec![&charge],
        };

        assert_eq!(
            running.next_charge_ahead(today()),
            Some(expected),
            "{:?} after {last_charge}",
            plan.interval
        );
    }
}

#[test]
fn the_next_charge_ahead_of_a_month_end_charge_keeps_its_anchor_day() {
    let sub = subscription_row("s", "S", "S");
    let plan = plan_row("p", "s", 1_000, "2026-01-01", None);
    let charge = line("l1", "2026-01-31", -1_000, "S");
    let running = Running {
        sub: &sub,
        plans: vec![&plan],
        charges: vec![&charge],
    };

    for (on, expected) in [
        (day(2026, 2, 10), day(2026, 2, 28)),
        (day(2026, 3, 1), day(2026, 3, 31)),
    ] {
        assert_eq!(running.next_charge_ahead(on), Some(expected), "{on}");
    }
}

#[test]
fn the_next_charge_ahead_of_a_plan_without_a_charge_follows_its_start_in_steps() {
    let sub = subscription_row("s", "S", "S");
    let plan = plan_row("p", "s", 1_000, "2026-01-31", None);
    let running = Running {
        sub: &sub,
        plans: vec![&plan],
        charges: vec![],
    };

    assert_eq!(
        running.next_charge_ahead(day(2026, 3, 1)),
        Some(day(2026, 3, 31))
    );
    assert_eq!(
        running.next_charge_ahead(day(2026, 2, 10)),
        Some(day(2026, 2, 28))
    );
}

#[test]
fn an_ended_subscription_has_no_next_charge_ahead() {
    let ended = SubscriptionRow {
        ended_on: Some("2026-09-30".into()),
        ..subscription_row("s", "S", "S")
    };
    let plan = plan_row("p", "s", 1_000, "2026-01-01", None);
    let running = Running {
        sub: &ended,
        plans: vec![&plan],
        charges: vec![],
    };

    assert_eq!(running.next_charge_ahead(today()), None);
}

#[test]
fn the_current_plan_is_the_one_in_effect_today_and_before_the_first_it_is_the_first() {
    let sub = subscription_row("s", "S", "S");
    let first = plan_row("first", "s", 1_000, "2026-01-01", Some("2026-05-31"));
    let second = plan_row("second", "s", 1_200, "2026-06-01", None);
    let running = Running {
        sub: &sub,
        plans: vec![&first, &second],
        charges: vec![],
    };

    for (on, expected) in [
        (day(2025, 12, 31), "first"),
        (day(2026, 3, 1), "first"),
        (day(2026, 11, 13), "second"),
    ] {
        assert_eq!(
            running.current(on).map(|p| p.id.as_str()),
            Some(expected),
            "{on}"
        );
    }
}

#[test]
fn the_monthly_cost_divides_the_plans_euro_amount_by_its_interval() {
    let sub = subscription_row("s", "S", "S");
    for (cents, interval, expected) in [
        (1_299, Interval::Monthly, 1_299),
        (1_836, Interval::EveryTwoMonths, 918),
        (2_997, Interval::Quarterly, 999),
        (12_000, Interval::Yearly, 1_000),
        (10_000, Interval::Yearly, 833),
        (10_006, Interval::Yearly, 834),
        (1_000, Interval::Quarterly, 333),
        (2_000, Interval::Quarterly, 667),
    ] {
        let plan = plan_with(
            plan_row("p", "s", cents, "2026-01-01", None),
            interval,
            "EUR",
        );
        let running = Running {
            sub: &sub,
            plans: vec![&plan],
            charges: vec![],
        };
        assert_eq!(
            running.monthly_cents(today()),
            Some(expected),
            "{interval:?}"
        );
        assert_eq!(running.charge_cents(today()), Some(cents), "{interval:?}");
    }
}

#[test]
fn a_plan_in_another_currency_costs_what_its_last_charge_cost_in_euro() {
    let sub = subscription_row("s", "S", "S");
    let usd = plan_with(
        plan_row("p", "s", 2_400, "2026-01-01", None),
        Interval::Monthly,
        "USD",
    );
    let charge = line("l1", "2026-10-10", -2_248, "S");
    let with_charge = Running {
        sub: &sub,
        plans: vec![&usd],
        charges: vec![&charge],
    };
    let without_charge = Running {
        sub: &sub,
        plans: vec![&usd],
        charges: vec![],
    };

    assert_eq!(with_charge.monthly_cents(today()), Some(2_248));
    assert_eq!(with_charge.charge_cents(today()), Some(2_248));
    assert_eq!(without_charge.monthly_cents(today()), None);
    assert_eq!(without_charge.charge_cents(today()), None);
}

// edit

#[test]
fn creating_a_subscription_stores_it_with_its_first_plan_and_names_the_change() {
    let (_dir, db) = imported(&[]);
    let mut new = streamflix();
    new.name = " Streamflix ".into();
    new.tone = 7;
    new.category = " Media ".into();
    new.currency = "usd".into();
    new.match_text = " STREAMFLIX ".into();
    new.exact_only = true;
    new.active = false;
    new.ended_on = None;

    let written = edit::create(&db, &new, today(), NOW, Source::Ui).unwrap();

    assert_eq!(written.label, "New Subscription: Streamflix");
    let (subscriptions, plans) = rows(&db);
    let id = subscriptions[0].id.clone();
    assert_eq!(
        subscriptions,
        [SubscriptionRow {
            id: id.clone(),
            name: "Streamflix".into(),
            tone: 1,
            category: "Media".into(),
            ended_on: Some("2026-11-13".into()),
            reminder: Reminder::Off,
            item_key: None,
            match_text: "STREAMFLIX".into(),
            exact_only: true,
            notes: String::new(),
            created_at: NOW,
        }]
    );
    assert_eq!(
        plans,
        [PlanRow {
            id: plans[0].id.clone(),
            subscription_id: id,
            name: "Standard".into(),
            cents: 1_299,
            currency: "USD".into(),
            interval: Interval::Monthly,
            start: "2026-01-01".into(),
            end: None,
            created_at: NOW,
        }]
    );
}

#[test]
fn a_negative_tone_wraps_into_the_six_tones() {
    let (_dir, db) = imported(&[]);
    let mut new = streamflix();
    new.tone = -1;

    edit::create(&db, &new, today(), NOW, Source::Ui).unwrap();

    let sub = rows(&db).0.remove(0);
    assert_eq!((sub.tone, sub.exact_only), (5, false));
}

#[test]
fn an_item_of_the_year_is_accepted() {
    let (_dir, db) = imported(&[]);
    let mut new = streamflix();
    new.item_key = Some("books".into());

    edit::create(&db, &new, today(), NOW, Source::Ui).unwrap();

    assert_eq!(rows(&db).0[0].item_key.as_deref(), Some("books"));
}

#[test]
fn a_blank_bank_text_is_accepted_and_stored_empty() {
    let (_dir, db) = imported(&[]);
    let mut new = streamflix();
    new.match_text = "   ".into();

    edit::create(&db, &new, today(), NOW, Source::Ui).unwrap();

    let (subscriptions, plans) = rows(&db);
    assert_eq!(subscriptions[0].match_text, "");
    assert_eq!(plans.len(), 1);
}

#[test]
fn a_subscription_without_bank_text_takes_no_line_as_its_charge_even_at_the_plans_amount() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let mut new = streamflix();
    new.match_text = String::new();

    let id = add(&db, &new);

    assert_eq!(linked_dates(&db, &id), Vec::<String>::new());
    assert!(decisions(&db).values().all(|d| d.subscription_id.is_none()));
    let book = book(&db);
    let sub = book.find(&id).unwrap();
    assert!(book.running(sub).charges.is_empty());
}

#[test]
fn notes_are_saved_without_trailing_whitespace_and_come_back_in_the_edit_form() {
    let (_dir, db) = imported(&[]);
    let mut new = streamflix();
    new.notes = "Cancel in the app.\nPaid by the family card. \n\n".into();

    let id = add(&db, &new);

    let expected = "Cancel in the app.\nPaid by the family card.";
    assert_eq!(rows(&db).0[0].notes, expected);
    assert_eq!(detail_of(&db, &id).form.notes, expected);
}

#[test]
fn an_invalid_form_names_the_field_and_writes_nothing() {
    let (_dir, db) = imported(&[]);
    let base = streamflix();
    let cases = [
        (
            "subscription.name",
            SubscriptionForm {
                name: "  ".into(),
                ..base.clone()
            },
        ),
        (
            "subscription.item",
            SubscriptionForm {
                item_key: Some("no-such-item".into()),
                ..base.clone()
            },
        ),
        (
            "subscription.amount",
            SubscriptionForm {
                amount: "abc".into(),
                ..base.clone()
            },
        ),
        (
            "subscription.amount",
            SubscriptionForm {
                amount: "0".into(),
                ..base.clone()
            },
        ),
        (
            "subscription.currency",
            SubscriptionForm {
                currency: "EURO".into(),
                ..base.clone()
            },
        ),
        (
            "subscription.currency",
            SubscriptionForm {
                currency: "E1R".into(),
                ..base.clone()
            },
        ),
        (
            "subscription.start",
            SubscriptionForm {
                start: "soon".into(),
                ..base.clone()
            },
        ),
        (
            "subscription.endedOn",
            SubscriptionForm {
                active: false,
                ended_on: Some("someday".into()),
                ..base.clone()
            },
        ),
    ];

    for (field, invalid) in cases {
        let result = edit::create(&db, &invalid, today(), NOW, Source::Ui);
        assert_eq!(field_of(result), field, "{invalid:?}");
    }

    assert_eq!(rows(&db), (vec![], vec![]));
}

#[test]
fn creating_a_subscription_links_the_lines_it_matches_in_the_same_op() {
    let (_dir, db) = imported(&[month(9), month(10)]);

    let id = add(&db, &streamflix());

    assert_eq!(linked_dates(&db, &id), ["2026-09-07", "2026-10-07"]);
    let decision = decisions(&db)[&line_dated(&db, "2026-10-07", "STREAMFLIX").id].clone();
    assert_eq!(
        (
            decision.kind,
            decision.item_key.clone(),
            decision.rule_id.clone(),
            decision.by_hand()
        ),
        (Action::Subscription, None, Some(id), false)
    );
    db.undo().unwrap().unwrap();
    assert_eq!(decisions(&db), HashMap::new());
    assert_eq!(rows(&db), (vec![], vec![]));
}

#[test]
fn a_foreign_plan_links_charges_by_their_original_amount() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let mut lumen = form("Lumen AI", "LUMEN AI", "24.00");
    lumen.currency = "USD".into();

    let id = add(&db, &lumen);

    assert_eq!(linked_dates(&db, &id), ["2026-09-10", "2026-10-10"]);
}

#[test]
fn a_line_at_another_amount_is_never_linked_by_creating_a_subscription() {
    let (_dir, db) = imported(&[month(10)]);
    let mut exact_only = form("Exact", "STREAMFLIX", "13.00");
    exact_only.exact_only = true;

    let asking = add(&db, &form("Asking", "STREAMFLIX", "13.00"));
    let strict = add(&db, &exact_only);

    assert_eq!(linked_dates(&db, &asking), Vec::<String>::new());
    assert_eq!(linked_dates(&db, &strict), Vec::<String>::new());
}

#[test]
fn a_subscription_never_links_a_credit() {
    let (_dir, db) = imported(&[month(10)]);
    let salary = form("Salary", "NORDWIND", "2850.00");

    let id = add(&db, &salary);

    assert_eq!(linked_dates(&db, &id), Vec::<String>::new());
}

#[test]
fn a_rule_decides_a_line_before_a_subscription_does() {
    let (_dir, db) = imported(&[month(10)]);
    rules::save(
        &db,
        None,
        &RuleForm {
            contains: vec!["STREAMFLIX".into()],
            amount: None,
            tolerance: None,
            account_id: None,
            own_counterparty: false,
            action: Action::Ignore,
            item_key: None,
        },
        NOW,
        Source::Ui,
    )
    .unwrap();

    let id = add(&db, &streamflix());

    assert_eq!(linked_dates(&db, &id), Vec::<String>::new());
    let decision = &decisions(&db)[&line_dated(&db, "2026-10-07", "STREAMFLIX").id];
    assert_eq!(decision.kind, Action::Ignore);
}

#[test]
fn a_hand_decision_is_not_taken_over_by_a_new_subscription() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let october = line_dated(&db, "2026-10-07", "STREAMFLIX");
    review::decide(
        &db,
        &october.id,
        Action::Ignore,
        None,
        None,
        false,
        NOW,
        Source::Ui,
    )
    .unwrap();

    let id = add(&db, &streamflix());

    assert_eq!(linked_dates(&db, &id), ["2026-09-07"]);
    assert_eq!(decisions(&db)[&october.id].kind, Action::Ignore);
}

#[test]
fn a_plan_every_two_months_keeps_its_interval_when_read_back() {
    let (_dir, db) = imported(&[]);
    let mut new = form("Rundfunk Demo", "RUNDFUNK DEMO", "18.36");
    new.interval = Interval::EveryTwoMonths;

    add(&db, &new);

    let (_, plans) = rows(&db);
    assert_eq!(
        (plans[0].cents, plans[0].interval),
        (1_836, Interval::EveryTwoMonths)
    );
}

#[test]
fn editing_changes_the_subscription_and_its_current_plan_in_place_and_names_the_change() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let id = add(&db, &streamflix());
    let mut changed = streamflix();
    changed.name = "Streamflix Plus".into();
    changed.amount = "15.99".into();
    changed.interval = Interval::Quarterly;
    changed.reminder = Reminder::OneWeek;
    changed.start = "2030-01-01".into();

    let written = edit::update(&db, &id, &changed, today(), NOW + 1, Source::Ui).unwrap();

    assert_eq!(written.label, "Edit Subscription: Streamflix Plus");
    let (subscriptions, plans) = rows(&db);
    assert_eq!(
        (
            subscriptions[0].name.as_str(),
            subscriptions[0].reminder,
            subscriptions[0].created_at
        ),
        ("Streamflix Plus", Reminder::OneWeek, NOW)
    );
    assert_eq!(plans.len(), 1);
    assert_eq!(
        (plans[0].cents, plans[0].interval, plans[0].start.as_str()),
        (1_599, Interval::Quarterly, "2026-01-01")
    );
    assert_eq!(linked_dates(&db, &id), Vec::<String>::new());
}

#[test]
fn editing_the_text_and_price_moves_the_links_to_the_lines_now_matched() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let id = add(&db, &streamflix());
    let mut lumen = form("Streamflix", "LUMEN AI", "24.00");
    lumen.currency = "USD".into();

    edit::update(&db, &id, &lumen, today(), NOW, Source::Ui).unwrap();

    assert_eq!(linked_dates(&db, &id), ["2026-09-10", "2026-10-10"]);
    db.undo().unwrap().unwrap();
    assert_eq!(linked_dates(&db, &id), ["2026-09-07", "2026-10-07"]);
}

#[test]
fn editing_an_unknown_subscription_is_not_found_and_an_invalid_edit_changes_nothing() {
    let (_dir, db) = imported(&[]);
    let id = add(&db, &streamflix());
    let before = rows(&db);

    let missing = edit::update(
        &db,
        "no-such-subscription",
        &streamflix(),
        today(),
        NOW,
        Source::Ui,
    );
    let mut broken = streamflix();
    broken.name = "".into();
    let invalid = edit::update(&db, &id, &broken, today(), NOW, Source::Ui);

    assert!(matches!(missing, Err(AppError::NotFound(_))), "{missing:?}");
    assert_eq!(field_of(invalid), "subscription.name");
    assert_eq!(rows(&db), before);
}

#[test]
fn a_plan_change_ends_the_current_plan_the_day_before_and_relinks_the_charges() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let id = add(&db, &streamflix());

    let written = edit::change_plan(
        &db,
        &id,
        &plan_form(" Premium ", "15.99", "2026-10-01"),
        NOW + 1,
        Source::Ui,
    )
    .unwrap();

    assert_eq!(written.label, "Change Plan: Streamflix");
    let plans = rows(&db).1;
    assert_eq!(
        plans
            .iter()
            .map(|p| (p.name.as_str(), p.cents, p.start.as_str(), p.end.as_deref()))
            .collect::<Vec<_>>(),
        [
            ("Standard", 1_299, "2026-01-01", Some("2026-09-30")),
            ("Premium", 1_599, "2026-10-01", None),
        ]
    );
    assert_eq!(linked_dates(&db, &id), ["2026-09-07"]);
}

#[test]
fn a_plan_change_to_the_price_the_lines_show_links_them_again() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let id = add(&db, &form("Streamflix", "STREAMFLIX", "9.99"));
    assert_eq!(linked_dates(&db, &id), Vec::<String>::new());

    edit::change_plan(
        &db,
        &id,
        &plan_form("Standard", "12.99", "2026-09-01"),
        NOW,
        Source::Ui,
    )
    .unwrap();

    assert_eq!(linked_dates(&db, &id), ["2026-09-07", "2026-10-07"]);
}

#[test]
fn a_plan_change_needs_a_start_after_the_current_plans_start() {
    let (_dir, db) = imported(&[]);
    let id = add(&db, &streamflix());
    let before = rows(&db);

    for start in ["2026-01-01", "2025-12-01", "next week"] {
        let result = edit::change_plan(
            &db,
            &id,
            &plan_form("Premium", "15.99", start),
            NOW,
            Source::Ui,
        );
        assert_eq!(field_of(result), "subscription.start", "{start}");
    }

    assert_eq!(rows(&db), before);
}

#[test]
fn a_plan_change_without_a_name_keeps_the_current_plans_name() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let id = add(&db, &streamflix());
    edit::change_plan(
        &db,
        &id,
        &plan_form("Premium", "15.99", "2026-09-01"),
        NOW,
        Source::Ui,
    )
    .unwrap();

    edit::change_plan(
        &db,
        &id,
        &plan_form("  ", "17.99", "2026-10-01"),
        NOW + 1,
        Source::Ui,
    )
    .unwrap();

    assert_eq!(
        rows(&db)
            .1
            .iter()
            .map(|p| (p.name.as_str(), p.cents))
            .collect::<Vec<_>>(),
        [("Standard", 1_299), ("Premium", 1_599), ("Premium", 1_799)]
    );
}

#[test]
fn a_plan_change_needs_an_amount_and_a_currency() {
    let (_dir, db) = imported(&[]);
    let id = add(&db, &streamflix());
    let base = plan_form("Premium", "15.99", "2026-10-01");
    let cases = [
        (
            "subscription.amount",
            PlanForm {
                amount: "0".into(),
                ..base.clone()
            },
        ),
        (
            "subscription.currency",
            PlanForm {
                currency: "".into(),
                ..base.clone()
            },
        ),
    ];

    for (field, invalid) in cases {
        let result = edit::change_plan(&db, &id, &invalid, NOW, Source::Ui);
        assert_eq!(field_of(result), field, "{invalid:?}");
    }

    assert_eq!(rows(&db).1.len(), 1);
}

#[test]
fn a_plan_change_of_an_unknown_subscription_is_not_found() {
    let (_dir, db) = imported(&[]);

    let result = edit::change_plan(
        &db,
        "no-such-subscription",
        &plan_form("Premium", "15.99", "2026-10-01"),
        NOW,
        Source::Ui,
    );

    assert!(matches!(result, Err(AppError::NotFound(_))), "{result:?}");
}

#[test]
fn ending_a_subscription_unlinks_the_charges_after_its_last_day_and_resuming_links_them_again() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let id = add(&db, &streamflix());

    let ended = edit::set_ended(&db, &id, Some("2026-09-30"), NOW, Source::Ui).unwrap();

    assert_eq!(ended.label, "End Subscription: Streamflix");
    assert_eq!(rows(&db).0[0].ended_on.as_deref(), Some("2026-09-30"));
    assert_eq!(linked_dates(&db, &id), ["2026-09-07"]);

    let resumed = edit::set_ended(&db, &id, None, NOW, Source::Ui).unwrap();

    assert_eq!(resumed.label, "Resume Subscription: Streamflix");
    assert_eq!(rows(&db).0[0].ended_on, None);
    assert_eq!(linked_dates(&db, &id), ["2026-09-07", "2026-10-07"]);
}

#[test]
fn ending_needs_a_real_date_and_an_existing_subscription() {
    let (_dir, db) = imported(&[]);
    let id = add(&db, &streamflix());

    let bad = edit::set_ended(&db, &id, Some("yesterday"), NOW, Source::Ui);
    let missing = edit::set_ended(&db, "no-such-subscription", None, NOW, Source::Ui);

    assert_eq!(field_of(bad), "subscription.endedOn");
    assert!(matches!(missing, Err(AppError::NotFound(_))), "{missing:?}");
    assert_eq!(rows(&db).0[0].ended_on, None);
}

#[test]
fn deleting_removes_the_subscription_its_plans_and_its_links_and_names_the_change() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let id = add(&db, &streamflix());
    edit::change_plan(
        &db,
        &id,
        &plan_form("Premium", "15.99", "2026-10-01"),
        NOW,
        Source::Ui,
    )
    .unwrap();

    let written = edit::delete(&db, &id, NOW, Source::Ui).unwrap();

    assert_eq!(written.label, "Delete Subscription: Streamflix");
    assert_eq!(rows(&db), (vec![], vec![]));
    assert_eq!(decisions(&db), HashMap::new());
}

#[test]
fn deleting_also_removes_hand_decisions_that_link_it_and_keeps_other_hand_decisions() {
    let (_dir, db) = imported(&[month(10)]);
    let id = add(&db, &form("Hand Club", "NO SUCH TEXT", "1.00"));
    let streaming = line_dated(&db, "2026-10-07", "STREAMFLIX");
    let cafe = line_dated(&db, "2026-10-21", "CAFE");
    review::decide(
        &db,
        &streaming.id,
        Action::Subscription,
        None,
        Some(id.clone()),
        false,
        NOW,
        Source::Ui,
    )
    .unwrap();
    review::decide(
        &db,
        &cafe.id,
        Action::Ignore,
        None,
        None,
        false,
        NOW,
        Source::Ui,
    )
    .unwrap();

    edit::delete(&db, &id, NOW, Source::Ui).unwrap();

    let remaining: Vec<String> = decisions(&db).into_keys().collect();
    assert_eq!(remaining, [cafe.id]);
}

#[test]
fn undoing_a_delete_restores_the_rows_and_the_links() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let id = add(&db, &streamflix());
    let rows_before = rows(&db);
    let links_before = decisions(&db);

    edit::delete(&db, &id, NOW, Source::Ui).unwrap();
    let undone = db.undo().unwrap().unwrap();

    assert_eq!(undone.label, "Delete Subscription: Streamflix");
    assert_eq!(rows(&db), rows_before);
    assert_eq!(decisions(&db), links_before);
}

#[test]
fn deleting_a_subscription_with_a_charge_in_a_closed_year_is_refused_and_changes_nothing() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let mut with_item = streamflix();
    with_item.item_key = Some("books".into());
    let id = add(&db, &with_item);
    set_year_state(&db, 2026, YearState::Closed);
    let rows_before = rows(&db);
    let links_before = decisions(&db);

    let result = edit::delete(&db, &id, NOW, Source::Ui);

    match result {
        Err(AppError::InvalidInput(message)) => assert_eq!(
            message,
            "It has charges in the closed tax year 2026; end it instead"
        ),
        other => panic!("expected a refusal, got {other:?}"),
    }
    assert_eq!(rows(&db), rows_before);
    assert_eq!(decisions(&db), links_before);
}

#[test]
fn a_subscription_whose_charges_are_all_in_open_years_is_deleted_although_another_year_is_closed() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let id = add(&db, &streamflix());
    set_year_state(&db, 2025, YearState::Closed);

    edit::delete(&db, &id, NOW, Source::Ui).unwrap();

    assert_eq!(rows(&db), (vec![], vec![]));
}

#[test]
fn deleting_an_unknown_subscription_is_not_found() {
    let (_dir, db) = imported(&[]);

    let result = edit::delete(&db, "no-such-subscription", NOW, Source::Ui);

    assert!(matches!(result, Err(AppError::NotFound(_))), "{result:?}");
}

// view

#[test]
fn the_next_charge_reads_as_today_tomorrow_a_day_or_a_day_with_the_year_beyond_a_month() {
    let today = day(2026, 11, 13);
    for (days, expected) in [
        (0, "Today"),
        (1, "Tomorrow"),
        (10, "23 Nov"),
        (31, "14 Dec"),
        (32, "15 Dec 2026"),
    ] {
        let next = today + chrono::Days::new(days);
        assert_eq!(fmt().next(next, today), expected, "{days} days");
    }
    let month_first = Format {
        number: NumberFormat::DotDecimal,
        order: DateOrder::MonthFirst,
    };
    assert_eq!(month_first.next(day(2026, 11, 23), today), "Nov 23");
}

#[test]
fn today_tomorrow_and_the_group_names_read_in_german() {
    use crate::i18n::with_lang;
    use crate::settings::Language;
    let today = day(2026, 11, 13);
    let (_dir, db) = imported(&[]);
    sub_with_plan(&db, "sub-today", "Today Club", 500, "2026-11-13");
    sub_with_plan(&db, "sub-tomorrow", "Tomorrow Club", 300, "2026-11-14");
    sub_with_plan(&db, "sub-cloud", "Cloud", 1_000, "2026-12-01");
    sub_with_plan(&db, "sub-later", "Later Club", 5_000, "2027-01-15");

    let view = with_lang(Language::De, || view(&db, ""));

    assert_eq!(
        (view.overview.active, view.overview.monthly.as_str()),
        (4, "€68.00")
    );
    let labels: Vec<&str> = view.groups.iter().map(|g| g.label.as_str()).collect();
    assert_eq!(labels, ["Nächste 7 Tage", "Nächste 30 Tage", "Später"]);
    let nexts: Vec<&str> = view.groups[0]
        .rows
        .iter()
        .map(|r| r.next.as_str())
        .collect();
    assert_eq!(nexts, ["Heute", "Morgen"]);
    assert_eq!(
        with_lang(Language::De, || fmt().next(today, today)),
        "Heute"
    );
}

fn running_row(id: &str, name: &str, next: &str, amount: &str) -> SubscriptionRowView {
    SubscriptionRowView {
        id: id.into(),
        name: name.into(),
        letter: letter(name),
        tone: 1,
        anv: false,
        interval: "Monthly".into(),
        change: None,
        next: next.into(),
        amount: amount.into(),
    }
}

fn sub_with_plan(db: &Db, id: &str, name: &str, cents: i64, start: &str) {
    insert_rows(
        db,
        &subscription_row(id, name, &name.to_uppercase()),
        &[plan_row(&format!("plan-{id}"), id, cents, start, None)],
    );
}

fn view(db: &Db, query: &str) -> super::view::SubscriptionsView {
    page(&book(db), vec![], query, None, today(), &fmt())
}

#[test]
fn active_subscriptions_are_grouped_by_next_charge_with_overdue_ones_first_and_ended_ones_apart() {
    let (_dir, db) = imported(&[]);
    sub_with_plan(&db, "sub-overdue", "Overdue Club", 500, "2026-11-01");
    sub_with_plan(&db, "sub-gym", "Gym", 2_000, "2026-11-16");
    sub_with_plan(&db, "sub-tomorrow", "Tomorrow Club", 300, "2026-11-14");
    sub_with_plan(&db, "sub-cloud", "Cloud", 1_000, "2026-12-01");
    sub_with_plan(&db, "sub-later", "Later Club", 5_000, "2027-01-15");
    insert_rows(
        &db,
        &SubscriptionRow {
            ended_on: Some("2026-08-31".into()),
            ..subscription_row("sub-old", "Old Club", "OLD CLUB")
        },
        &[plan_row("plan-old", "sub-old", 900, "2026-01-01", None)],
    );

    let view = view(&db, "");

    assert_eq!(
        (view.overview.active, view.overview.monthly.as_str()),
        (5, "€88.00")
    );
    assert_eq!(
        view.groups,
        [
            SubscriptionGroup {
                label: "Overdue".into(),
                total: "€5.00".into(),
                rows: vec![running_row("sub-overdue", "Overdue Club", "1 Nov", "€5.00")],
            },
            SubscriptionGroup {
                label: "Next 7 days".into(),
                total: "€23.00".into(),
                rows: vec![
                    running_row("sub-tomorrow", "Tomorrow Club", "Tomorrow", "€3.00"),
                    running_row("sub-gym", "Gym", "16 Nov", "€20.00"),
                ],
            },
            SubscriptionGroup {
                label: "Next 30 days".into(),
                total: "€10.00".into(),
                rows: vec![running_row("sub-cloud", "Cloud", "1 Dec", "€10.00")],
            },
            SubscriptionGroup {
                label: "Later".into(),
                total: "€50.00".into(),
                rows: vec![running_row(
                    "sub-later",
                    "Later Club",
                    "15 Jan 2027",
                    "€50.00"
                )],
            },
        ]
    );
    assert_eq!(
        view.ended,
        [EndedRowView {
            id: "sub-old".into(),
            name: "Old Club".into(),
            letter: "O".into(),
            tone: 1,
            interval: "Monthly".into(),
            ended: "Ended 31 Aug 2026".into(),
        }]
    );
    assert_eq!(
        (view.empty, view.categories.as_slice()),
        (false, ["Media".to_string()].as_slice())
    );
}

#[test]
fn a_next_charge_in_another_year_than_today_names_the_year_overdue_or_not() {
    for (today, next, expected) in [
        (day(2026, 11, 13), day(2025, 12, 20), "20 Dec 2025"),
        (day(2026, 11, 13), day(2026, 1, 5), "5 Jan"),
        (day(2026, 11, 13), day(2026, 11, 12), "12 Nov"),
        (day(2026, 12, 20), day(2027, 1, 2), "2 Jan 2027"),
    ] {
        assert_eq!(fmt().next(next, today), expected, "{next} from {today}");
    }
}

#[test]
fn a_charge_a_day_before_today_is_overdue_and_one_today_is_in_the_next_seven_days() {
    let (_dir, db) = imported(&[]);
    sub_with_plan(&db, "sub-yesterday", "Yesterday Club", 500, "2026-11-12");
    sub_with_plan(&db, "sub-today", "Today Club", 300, "2026-11-13");
    sub_with_plan(&db, "sub-last-year", "Last Year Club", 700, "2025-12-20");

    let view = view(&db, "");

    let shown: Vec<(&str, Vec<&str>)> = view
        .groups
        .iter()
        .map(|g| {
            (
                g.label.as_str(),
                g.rows.iter().map(|r| r.next.as_str()).collect(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("Overdue", vec!["20 Dec 2025", "12 Nov"]),
            ("Next 7 days", vec!["Today"]),
        ]
    );
}

#[test]
fn the_overdue_group_is_named_in_german() {
    use crate::i18n::with_lang;
    use crate::settings::Language;
    let (_dir, db) = imported(&[]);
    sub_with_plan(&db, "sub-yesterday", "Yesterday Club", 500, "2026-11-12");

    let view = with_lang(Language::De, || view(&db, ""));

    assert_eq!(view.groups[0].label, "Überfällig");
}

#[test]
fn a_subscription_without_bank_text_whose_start_has_passed_is_listed_ahead_not_overdue() {
    let (_dir, db) = imported(&[]);
    sub_with_plan(&db, "sub-matched", "Matched Club", 500, "2026-11-01");
    insert_rows(
        &db,
        &subscription_row("sub-reminder", "Reminder Club", ""),
        &[plan_row(
            "plan-reminder",
            "sub-reminder",
            700,
            "2026-11-01",
            None,
        )],
    );

    let view = view(&db, "");

    let shown: Vec<(&str, Vec<&str>)> = view
        .groups
        .iter()
        .map(|g| {
            (
                g.label.as_str(),
                g.rows.iter().map(|r| r.next.as_str()).collect(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [("Overdue", vec!["1 Nov"]), ("Next 30 days", vec!["1 Dec"])]
    );
    assert_eq!(view.groups[1].rows[0].id, "sub-reminder");
}

fn sub_in(db: &Db, id: &str, name: &str, category: &str, cents: i64, start: &str) {
    insert_rows(
        db,
        &SubscriptionRow {
            category: category.into(),
            ..subscription_row(id, name, &name.to_uppercase())
        },
        &[plan_row(&format!("plan-{id}"), id, cents, start, None)],
    );
}

fn ended_sub(db: &Db, id: &str, name: &str, category: &str) {
    insert_rows(
        db,
        &SubscriptionRow {
            category: category.into(),
            ended_on: Some("2026-08-31".into()),
            ..subscription_row(id, name, &name.to_uppercase())
        },
        &[plan_row(&format!("plan-{id}"), id, 900, "2026-01-01", None)],
    );
}

fn categorised(db: &Db) {
    sub_in(db, "sub-gym", "Gym", "Health", 2_000, "2026-11-16");
    sub_in(db, "sub-yoga", "Yoga", "Health", 3_000, "2026-11-20");
    sub_in(db, "sub-cloud", "Cloud", "Media", 1_000, "2026-12-01");
    sub_in(db, "sub-plain", "Plain", "", 400, "2026-12-20");
    insert_rows(
        db,
        &SubscriptionRow {
            category: "Health".into(),
            ended_on: Some("2026-08-31".into()),
            ..subscription_row("sub-old", "Old", "OLD")
        },
        &[plan_row("plan-old", "sub-old", 900, "2026-01-01", None)],
    );
}

fn view_in(db: &Db, category: Option<&str>) -> super::view::SubscriptionsView {
    page(&book(db), vec![], "", category, today(), &fmt())
}

fn overview_in(
    db: &Db,
    category: Option<&str>,
    on: NaiveDate,
) -> super::overview::SubscriptionsOverview {
    page(&book(db), vec![], "", category, on, &fmt()).overview
}

#[test]
fn a_category_pick_narrows_the_rows_and_the_overview_to_its_subscriptions() {
    let (_dir, db) = imported(&[]);
    categorised(&db);

    for (pick, names, ended, monthly, yearly, active) in [
        (
            None,
            vec!["Cloud", "Gym", "Plain", "Yoga"],
            vec!["Old"],
            "€64.00",
            "€768.00",
            4,
        ),
        (
            Some("Health"),
            vec!["Gym", "Yoga"],
            vec!["Old"],
            "€50.00",
            "€600.00",
            2,
        ),
        (Some(""), vec!["Plain"], vec![], "€4.00", "€48.00", 1),
        (Some("Nothing"), vec![], vec![], "€0.00", "€0.00", 0),
    ] {
        let shown = view_in(&db, pick);
        let mut rows: Vec<&str> = shown
            .groups
            .iter()
            .flat_map(|g| g.rows.iter().map(|r| r.name.as_str()))
            .collect();
        rows.sort_unstable();
        let old: Vec<&str> = shown.ended.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(rows, names, "{pick:?}");
        assert_eq!(old, ended, "{pick:?}");
        assert_eq!(
            (
                shown.overview.active,
                shown.overview.monthly.as_str(),
                shown.overview.yearly.as_str()
            ),
            (active, monthly, yearly),
            "{pick:?}"
        );
    }
}

#[test]
fn the_category_chips_list_each_category_of_an_active_subscription_by_name_with_none_last() {
    let (_dir, db) = imported(&[]);
    categorised(&db);
    sub_in(&db, "sub-reader", "Reader", "books", 700, "2026-12-10");
    ended_sub(&db, "sub-archive", "Archive", "Archive");

    let chips: Vec<(String, String, String)> = overview_in(&db, None, today())
        .categories
        .into_iter()
        .map(|c| (c.key, c.label, c.monthly))
        .collect();

    assert_eq!(
        chips,
        [
            ("books".into(), "books".into(), "€7.00".into()),
            ("Health".into(), "Health".into(), "€50.00".into()),
            ("Media".into(), "Media".into(), "€10.00".into()),
            ("".into(), "No category".into(), "€4.00".into()),
        ]
    );
}

#[test]
fn the_category_chips_stay_whole_while_a_category_is_picked() {
    let (_dir, db) = imported(&[]);
    categorised(&db);

    let all = overview_in(&db, None, today()).categories;

    for pick in [Some("Health"), Some(""), Some("Nothing")] {
        assert_eq!(overview_in(&db, pick, today()).categories, all, "{pick:?}");
    }
    assert_eq!(all.len(), 3);
}

#[test]
fn without_a_category_on_an_active_subscription_there_are_no_chips() {
    let (_dir, db) = imported(&[]);
    sub_in(&db, "sub-plain", "Plain", "", 400, "2026-12-20");
    ended_sub(&db, "sub-old", "Old", "Media");

    assert_eq!(overview_in(&db, None, today()).categories, vec![]);
    let (_empty_dir, empty) = imported(&[]);
    assert_eq!(overview_in(&empty, None, today()).categories, vec![]);
}

#[test]
fn the_chip_and_the_bar_travel_with_camel_case_names() {
    let (_dir, db) = imported(&[month(11)]);
    add(&db, &streamflix());

    let overview = overview_in(&db, None, today());

    assert_eq!(
        serde_json::to_value(&overview.categories[0]).unwrap(),
        json!({ "key": "Media", "label": "Media", "monthly": "€12.99" })
    );
    assert_eq!(
        serde_json::to_value(&overview.months[11]).unwrap(),
        json!({ "label": "Nov", "cents": 1_299, "amount": "€12.99", "current": true })
    );
    let shown = serde_json::to_value(&overview).unwrap();
    let mut keys: Vec<&str> = shown
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "active",
            "categories",
            "charged",
            "monthly",
            "months",
            "yearly"
        ]
    );
}

#[test]
fn the_no_category_chip_is_named_in_german() {
    use crate::i18n::with_lang;
    use crate::settings::Language;
    let (_dir, db) = imported(&[]);
    categorised(&db);

    let overview = with_lang(Language::De, || overview_in(&db, None, today()));

    assert_eq!(overview.categories.last().unwrap().label, "Ohne Kategorie");
}

fn streaming_and_lumen() -> (tempfile::TempDir, Db) {
    let (dir, db) = imported(&[month(9), month(10), month(11), month(12)]);
    add(&db, &streamflix());
    let mut lumen = form("Lumen AI", "LUMEN AI", "24.00");
    lumen.currency = "USD".into();
    lumen.category = "Tech".into();
    add(&db, &lumen);
    (dir, db)
}

#[test]
fn the_overview_has_twelve_months_ending_with_this_one_oldest_first() {
    let (_dir, db) = streaming_and_lumen();

    let months = overview_in(&db, None, today()).months;

    let labels: Vec<&str> = months.iter().map(|m| m.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Dec", "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov"
        ]
    );
    let current: Vec<bool> = months.iter().map(|m| m.current).collect();
    assert_eq!(current[..11], [false; 11]);
    assert!(current[11]);
}

#[test]
fn each_bar_sums_the_charges_of_its_calendar_month_and_ignores_months_outside_the_twelve() {
    let (_dir, db) = streaming_and_lumen();

    let overview = overview_in(&db, None, today());

    let bars: Vec<(i64, &str)> = overview
        .months
        .iter()
        .map(|m| (m.cents, m.amount.as_str()))
        .collect();
    let quiet = (0, "€0.00");
    let busy = (3_547, "€35.47");
    assert_eq!(
        bars,
        [
            quiet, quiet, quiet, quiet, quiet, quiet, quiet, quiet, quiet, busy, busy, busy
        ]
    );
    assert_eq!(overview.charged, "€106.41");
}

#[test]
fn a_charge_of_the_same_month_a_year_earlier_does_not_count_for_this_month() {
    let (_dir, db) = imported(&[month(1), month(2)]);
    add(&db, &streamflix());

    let overview = overview_in(&db, None, day(2027, 1, 20));

    let bars: Vec<(&str, i64, bool)> = overview
        .months
        .iter()
        .map(|m| (m.label.as_str(), m.cents, m.current))
        .collect();
    assert_eq!(bars.len(), 12);
    assert_eq!(bars[0], ("Feb", 1_299, false));
    assert_eq!(bars[11], ("Jan", 0, true));
    assert_eq!(overview.charged, "€12.99");
}

#[test]
fn the_charges_of_an_ended_subscription_still_count_in_the_months_and_the_total() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let id = add(&db, &streamflix());
    edit::set_ended(&db, &id, Some("2026-09-30"), NOW, Source::Ui).unwrap();

    let overview = overview_in(&db, None, today());

    assert_eq!(
        (
            overview.active,
            overview.monthly.as_str(),
            overview.charged.as_str()
        ),
        (0, "€0.00", "€12.99")
    );
    assert_eq!(overview.months[9].cents, 1_299);
    assert_eq!(overview.months[10].cents, 0);
}

#[test]
fn the_active_count_and_the_monthly_and_yearly_cost_cover_every_active_subscription() {
    let (_dir, db) = streaming_and_lumen();

    let overview = overview_in(&db, None, today());

    assert_eq!(
        (
            overview.active,
            overview.monthly.as_str(),
            overview.yearly.as_str()
        ),
        (2, "€35.47", "€425.64")
    );
}

#[test]
fn a_category_pick_narrows_the_months_and_the_charged_total_to_its_subscriptions() {
    let (_dir, db) = streaming_and_lumen();

    let overview = overview_in(&db, Some("Tech"), today());

    let cents: Vec<i64> = overview.months.iter().map(|m| m.cents).collect();
    assert_eq!(cents[9..], [2_248, 2_248, 2_248]);
    assert_eq!(cents[..9], [0; 9]);
    assert_eq!(overview.charged, "€67.44");
    assert_eq!((overview.active, overview.monthly.as_str()), (1, "€22.48"));
}

#[test]
fn an_ended_subscription_names_its_last_charge() {
    let (_dir, db) = imported(&[month(8)]);
    let id = add(&db, &streamflix());
    edit::set_ended(&db, &id, Some("2026-08-31"), NOW, Source::Ui).unwrap();

    let view = view(&db, "");

    assert_eq!(
        view.ended[0].ended,
        "Ended 31 Aug 2026 · last charge 7 Aug 2026"
    );
    assert_eq!(
        (view.overview.active, view.overview.monthly.as_str()),
        (0, "€0.00")
    );
    assert_eq!(view.groups, vec![]);
}

#[test]
fn the_next_charge_follows_the_last_linked_charge() {
    let (_dir, db) = imported(&[month(10), month(11)]);
    add(&db, &streamflix());

    let view = view(&db, "");

    assert_eq!(view.groups[0].label, "Next 30 days");
    assert_eq!(view.groups[0].rows[0].next, "7 Dec");
}

#[test]
fn the_search_keeps_subscriptions_whose_name_or_category_contains_it_but_the_overview_counts_all() {
    let (_dir, db) = imported(&[]);
    sub_with_plan(&db, "sub-gym", "Gym", 2_000, "2026-11-16");
    insert_rows(
        &db,
        &SubscriptionRow {
            category: "Health".into(),
            ..subscription_row("sub-yoga", "Yoga", "YOGA")
        },
        &[plan_row("plan-yoga", "sub-yoga", 3_000, "2026-11-20", None)],
    );
    sub_with_plan(&db, "sub-cloud", "Cloud", 1_000, "2026-12-01");

    for (query, expected) in [
        ("  GYM ", vec!["Gym"]),
        ("health", vec!["Yoga"]),
        ("o", vec!["Cloud", "Yoga"]),
        ("nothing", vec![]),
    ] {
        let shown = view(&db, query);
        let mut names: Vec<&str> = shown
            .groups
            .iter()
            .flat_map(|g| g.rows.iter().map(|r| r.name.as_str()))
            .collect();
        names.sort_unstable();
        assert_eq!(names, expected, "{query:?}");
        assert_eq!(
            (shown.overview.active, shown.overview.monthly.as_str()),
            (3, "€60.00"),
            "{query:?}"
        );
    }
}

#[test]
fn without_any_subscription_the_page_is_empty() {
    let (_dir, db) = imported(&[]);

    let view = view(&db, "");

    assert!(view.empty);
    assert_eq!(
        (view.overview.active, view.overview.monthly.as_str()),
        (0, "€0.00")
    );
    assert_eq!(
        (view.groups, view.ended, view.categories),
        (vec![], vec![], vec![])
    );
}

#[test]
fn the_page_says_how_many_tile_colors_the_sheet_cycles_through() {
    let (_dir, db) = imported(&[]);

    let view = view(&db, "");

    assert_eq!(view.tones, 6);
    assert_eq!(serde_json::to_value(&view).unwrap()["tones"], json!(6));
}

#[test]
fn the_match_count_travels_with_camel_case_names() {
    let found = match_count(&[], &streamflix(), today(), &fmt());

    assert_eq!(
        serde_json::to_value(&found).unwrap(),
        json!({
            "text": "No charge in the statements matches yet",
            "count": 0,
            "letter": "S",
            "startLabel": "First charge",
        })
    );
}

#[test]
fn without_bank_text_the_sheet_says_it_is_a_reminder_only_and_counts_no_charge() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let mut new = streamflix();
    new.match_text = String::new();

    let found = match_count(&all_lines(&db), &new, today(), &fmt());

    assert_eq!(
        found,
        MatchCount {
            text: "Not looked for in the statements: a reminder only".into(),
            count: 0,
            letter: "S".into(),
            start_label: "First charge".into(),
        }
    );
}

#[test]
fn the_blank_form_starts_on_the_given_day_with_the_default_reminder() {
    for reminder in Reminder::ALL {
        assert_eq!(
            blank("2026-11-13".into(), reminder),
            SubscriptionForm {
                name: String::new(),
                tone: 0,
                category: String::new(),
                active: true,
                ended_on: None,
                amount: String::new(),
                currency: "EUR".into(),
                interval: Interval::Monthly,
                start: "2026-11-13".into(),
                reminder,
                item_key: None,
                match_text: String::new(),
                exact_only: false,
                notes: String::new(),
            },
            "{reminder:?}"
        );
    }
}

#[test]
fn the_page_passes_the_years_items_through() {
    let (_dir, db) = imported(&[]);
    let items = rules::items(&db).unwrap();

    let view = page(&book(&db), items.clone(), "", None, today(), &fmt());

    assert_eq!(view.items, items);
}

#[test]
fn a_recent_price_change_shows_as_a_chip_with_its_direction_and_month() {
    for (cents, start, currency, expected) in [
        (1_200, "2026-10-01", "EUR", Some("+€2.00 since Oct")),
        (800, "2026-10-01", "EUR", Some("\u{2212}€2.00 since Oct")),
        (1_000, "2026-10-01", "EUR", None),
        (1_200, "2026-07-01", "EUR", None),
        (1_200, "2026-12-01", "EUR", None),
        (1_200, "2026-10-01", "USD", None),
    ] {
        let (_dir, db) = imported(&[]);
        insert_rows(
            &db,
            &subscription_row("sub-1", "Streamflix", "STREAMFLIX"),
            &[
                plan_row("plan-1", "sub-1", 1_000, "2026-01-01", Some("2026-09-30")),
                plan_with(
                    plan_row("plan-2", "sub-1", cents, start, None),
                    Interval::Monthly,
                    currency,
                ),
            ],
        );

        let view = view(&db, "");

        let change = view.groups[0].rows[0].change.as_deref();
        assert_eq!(change, expected, "{cents} {start} {currency}");
    }
}

#[test]
fn a_plan_in_another_currency_shows_its_price_in_the_interval_text() {
    let (_dir, db) = imported(&[month(10)]);
    let mut lumen = form("Lumen AI", "LUMEN AI", "24.00");
    lumen.currency = "USD".into();
    lumen.item_key = Some("books".into());
    add(&db, &lumen);

    let view = view(&db, "");

    let row = &view.groups[0].rows[0];
    assert_eq!(
        (row.interval.as_str(), row.anv, row.amount.as_str()),
        ("Monthly · USD 24.00", true, "€22.48")
    );
}

#[test]
fn the_sheet_counts_the_charges_a_form_would_match() {
    let (_dir, db) = imported(&[month(9), month(10), month(11)]);
    let lines = all_lines(&db);
    let mut lumen = form("Lumen AI", "LUMEN AI", "24.00");
    lumen.currency = "USD".into();
    let mut quarterly = streamflix();
    quarterly.interval = Interval::Quarterly;

    for (draft, count, letter, text) in [
        (
            streamflix(),
            3,
            "S",
            "Matches 3 charges, the last on 7 Nov 2026",
        ),
        (lumen, 3, "L", "Matches 3 charges, the last on 10 Nov 2026"),
        (
            quarterly,
            2,
            "S",
            "Matches 2 charges, the last on 7 Nov 2026",
        ),
        (
            form("Streamflix", "STREAMFLIX", "13.00"),
            0,
            "S",
            "No charge in the statements matches yet",
        ),
        (
            form("Nothing", "NO SUCH TEXT", "1.00"),
            0,
            "N",
            "No charge in the statements matches yet",
        ),
    ] {
        assert_eq!(
            match_count(&lines, &draft, today(), &fmt()),
            MatchCount {
                text: text.into(),
                count,
                letter: letter.into(),
                start_label: "First charge".into(),
            },
            "{}",
            draft.name
        );
    }
}

#[test]
fn the_start_label_says_first_charge_before_today_and_next_charge_from_today_on() {
    let lines: Vec<TransactionRow> = vec![];
    for (start, expected) in [
        ("2026-11-12", "First charge"),
        ("2026-11-13", "Next charge"),
        ("2026-12-01", "Next charge"),
        ("soon", "Next charge"),
        ("", "Next charge"),
    ] {
        let mut draft = streamflix();
        draft.start = start.into();

        let found = match_count(&lines, &draft, today(), &fmt());

        assert_eq!(found.start_label, expected, "{start:?}");
    }
}

#[test]
fn the_sheet_letter_is_empty_for_a_name_without_letters_or_digits() {
    let mut draft = streamflix();
    draft.name = "--".into();

    let found = match_count(&[], &draft, today(), &fmt());

    assert_eq!(found.letter, "");
}

#[test]
fn a_single_matching_charge_is_named_with_its_day() {
    let (_dir, db) = imported(&[month(10)]);

    let found = match_count(&all_lines(&db), &streamflix(), today(), &fmt());

    assert_eq!(
        found,
        MatchCount {
            text: "Matches 1 charge, on 7 Oct 2026".into(),
            count: 1,
            letter: "S".into(),
            start_label: "First charge".into(),
        }
    );
}

#[test]
fn a_new_sheet_starts_from_a_bank_line() {
    let (_dir, db) = imported(&[month(10)]);
    let streaming = line_dated(&db, "2026-10-07", "STREAMFLIX");
    let lumen = line_dated(&db, "2026-10-10", "LUMEN AI");

    let from_streaming = db
        .read(|c| prefill(c, &streaming.id, None, Reminder::Off, &fmt()))
        .unwrap();
    let from_lumen = db
        .read(|c| prefill(c, &lumen.id, None, Reminder::Off, &fmt()))
        .unwrap();

    assert_eq!(
        from_streaming,
        SubscriptionForm {
            name: "STREAMFLIX WIEN 1010".into(),
            tone: 2,
            category: String::new(),
            active: true,
            ended_on: None,
            amount: "12.99".into(),
            currency: "EUR".into(),
            interval: Interval::Monthly,
            start: "2026-10-07".into(),
            reminder: Reminder::Off,
            item_key: None,
            match_text: "STREAMFLIX".into(),
            exact_only: false,
            notes: String::new(),
        }
    );
    assert_eq!(
        (
            from_lumen.amount.as_str(),
            from_lumen.currency.as_str(),
            from_lumen.match_text.as_str()
        ),
        ("24.00", "USD", "LUMEN")
    );
}

#[test]
fn a_new_sheet_starts_at_the_oldest_line_of_the_account_with_the_match_text() {
    let (_dir, db) = imported(&[month(8), month(9), month(10)]);
    let october = line_dated(&db, "2026-10-07", "STREAMFLIX");

    let form = db
        .read(|c| prefill(c, &october.id, None, Reminder::Off, &fmt()))
        .unwrap();

    assert_eq!(form.start, "2026-08-07");
}

#[test]
fn a_new_sheet_ignores_matching_lines_of_another_account() {
    let mut other = month(7);
    other.iban = "AT94 1999 9000 0000 0002".into();
    let (_dir, db) = imported(&[other, month(9), month(10)]);
    let october = line_dated(&db, "2026-10-07", "STREAMFLIX");
    let in_other_account = line_dated(&db, "2026-07-07", "STREAMFLIX");
    assert_ne!(in_other_account.account_id, october.account_id);

    let form = db
        .read(|c| prefill(c, &october.id, None, Reminder::Off, &fmt()))
        .unwrap();

    assert_eq!(form.start, "2026-09-07");
}

#[test]
fn a_selected_term_narrows_which_lines_set_the_start() {
    let (_dir, db) = imported(&[month(9), month(10)]);
    let october = line_dated(&db, "2026-10-07", "STREAMFLIX");

    let whole = db
        .read(|c| prefill(c, &october.id, None, Reminder::Off, &fmt()))
        .unwrap();
    let narrowed = db
        .read(|c| prefill(c, &october.id, Some("06.10."), Reminder::Off, &fmt()))
        .unwrap();

    assert_eq!(
        (whole.start.as_str(), narrowed.start.as_str()),
        ("2026-09-07", "2026-10-07")
    );
}

#[test]
fn a_new_sheet_types_the_amount_the_way_the_number_format_reads() {
    let (_dir, db) = imported(&[month(10)]);
    let streaming = line_dated(&db, "2026-10-07", "STREAMFLIX");
    let comma = Format {
        number: NumberFormat::CommaDecimal,
        order: DateOrder::DayFirst,
    };

    let form = db
        .read(|c| prefill(c, &streaming.id, None, Reminder::Off, &comma))
        .unwrap();

    assert_eq!((form.amount.as_str(), form.exact_only), ("12,99", false));
}

#[test]
fn a_new_sheet_for_an_unknown_line_is_not_found() {
    let (_dir, db) = imported(&[]);

    let result = db.read(|c| prefill(c, "no-such-line", None, Reminder::Off, &fmt()));

    assert!(matches!(result, Err(AppError::NotFound(_))), "{result:?}");
}

#[test]
fn a_new_sheet_matches_on_the_text_selected_in_the_line() {
    let (_dir, db) = imported(&[month(10)]);
    let streaming = line_dated(&db, "2026-10-07", "STREAMFLIX");

    let form = db
        .read(|c| {
            prefill(
                c,
                &streaming.id,
                Some("  wien   1010 "),
                Reminder::Off,
                &fmt(),
            )
        })
        .unwrap();

    assert_eq!(form.match_text, "WIEN 1010");
}

#[test]
fn a_new_sheet_refuses_a_selection_that_is_not_in_the_line() {
    let (_dir, db) = imported(&[month(10)]);
    let streaming = line_dated(&db, "2026-10-07", "STREAMFLIX");

    for term in ["LUMEN", "WI"] {
        let result = db.read(|c| prefill(c, &streaming.id, Some(term), Reminder::Off, &fmt()));

        assert!(
            matches!(&result, Err(AppError::InvalidField { field, .. }) if field == "review.term"),
            "{term}: {result:?}"
        );
    }
}

#[test]
fn a_new_sheet_starts_with_the_default_reminder_from_settings() {
    let (_dir, db) = imported(&[month(10)]);
    let streaming = line_dated(&db, "2026-10-07", "STREAMFLIX");

    for reminder in Reminder::ALL {
        let form = db
            .read(|c| prefill(c, &streaming.id, None, reminder, &fmt()))
            .unwrap();

        assert_eq!(form.reminder, reminder);
    }
}

#[test]
fn a_new_sheet_takes_its_interval_from_the_gaps_between_the_matching_lines() {
    for (months, expected) in [
        (vec![10], Interval::Monthly),
        (vec![8, 9, 10], Interval::Monthly),
        (vec![8, 10], Interval::EveryTwoMonths),
        (vec![4, 7, 10], Interval::Quarterly),
    ] {
        let statements: Vec<Statement> = months.iter().map(|m| month(*m)).collect();
        let (_dir, db) = imported(&statements);
        let newest = line_dated(&db, "2026-10-07", "STREAMFLIX");

        let form = db
            .read(|c| prefill(c, &newest.id, None, Reminder::Off, &fmt()))
            .unwrap();

        assert_eq!(form.interval, expected, "{months:?}");
    }
}

#[test]
fn the_interval_of_charges_is_the_median_gap_between_them() {
    let dates = |days: &[&str]| -> Vec<NaiveDate> {
        days.iter()
            .map(|d| crate::date::parse(d).unwrap())
            .collect()
    };

    for (charges, expected) in [
        (vec![], Interval::Monthly),
        (vec!["2026-01-05"], Interval::Monthly),
        (vec!["2026-01-05", "2026-02-05"], Interval::Monthly),
        (vec!["2026-01-05", "2026-04-05"], Interval::Quarterly),
        (vec!["2026-01-05", "2027-01-05"], Interval::Yearly),
        (
            vec!["2026-01-05", "2026-02-05", "2026-03-05", "2026-06-05"],
            Interval::Monthly,
        ),
        (
            vec!["2025-01-05", "2025-04-05", "2025-07-05", "2025-08-05"],
            Interval::Quarterly,
        ),
    ] {
        assert_eq!(interval_of(&dates(&charges)), expected, "{charges:?}");
    }
}

#[test]
fn a_gap_between_charges_picks_the_nearest_interval() {
    for (days, expected) in [
        (1, Interval::Monthly),
        (45, Interval::Monthly),
        (46, Interval::EveryTwoMonths),
        (61, Interval::EveryTwoMonths),
        (75, Interval::EveryTwoMonths),
        (76, Interval::Quarterly),
        (135, Interval::Quarterly),
        (136, Interval::Yearly),
        (400, Interval::Yearly),
    ] {
        assert_eq!(Interval::from_gap(days), expected, "{days}");
    }
}

#[test]
fn a_plan_change_names_the_last_day_of_the_current_plan_in_the_system_date_order() {
    let month_first = Format {
        number: NumberFormat::DotDecimal,
        order: DateOrder::MonthFirst,
    };

    assert_eq!(
        plan_ends("2026-04-01", &fmt()).as_deref(),
        Some("31 Mar 2026")
    );
    assert_eq!(
        plan_ends("2026-04-01", &month_first).as_deref(),
        Some("Mar 31, 2026")
    );
    assert_eq!(
        plan_ends("2026-01-01", &fmt()).as_deref(),
        Some("31 Dec 2025")
    );
    assert_eq!(plan_ends("soon", &fmt()), None);
    assert_eq!(plan_ends("", &fmt()), None);
}

#[test]
fn the_page_offers_the_intervals_and_reminders_with_their_labels() {
    let (_dir, db) = imported(&[]);

    let view = page(&book(&db), vec![], "", None, today(), &fmt());

    assert_eq!(
        serde_json::to_value(&view.intervals).unwrap(),
        json!([
            { "value": "monthly", "label": "Monthly" },
            { "value": "every_two_months", "label": "Every 2 Months" },
            { "value": "quarterly", "label": "Quarterly" },
            { "value": "yearly", "label": "Yearly" },
        ])
    );
    assert_eq!(
        serde_json::to_value(&view.reminders).unwrap(),
        json!([
            { "value": "off", "label": "Off" },
            { "value": "one_day", "label": "1 day before" },
            { "value": "three_days", "label": "3 days before" },
            { "value": "one_week", "label": "1 week before" },
        ])
    );
}

// detail

fn months_with(plan: impl Fn(&str) -> (Option<u32>, String)) -> Vec<TimelineMonth> {
    [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ]
    .iter()
    .map(|name| {
        let (index, tip) = plan(name);
        TimelineMonth {
            label: name[..1].into(),
            plan: index,
            tip,
        }
    })
    .collect()
}

#[test]
fn the_detail_shows_amount_next_charge_timeline_plans_rule_charges_and_the_edit_form() {
    let (_dir, db) = imported(&[month(9), month(10), month(11)]);
    let id = add(&db, &streamflix());

    let detail = detail_of(&db, &id);

    let sep = line_dated(&db, "2026-09-07", "STREAMFLIX");
    let oct = line_dated(&db, "2026-10-07", "STREAMFLIX");
    let nov = line_dated(&db, "2026-11-07", "STREAMFLIX");
    assert_eq!(
        (
            detail.name.as_str(),
            detail.letter.as_str(),
            detail.tone,
            detail.interval.as_str(),
            detail.amount.as_str(),
            detail.next.as_deref(),
            detail.ended.as_deref(),
            detail.year,
        ),
        (
            "Streamflix",
            "S",
            1,
            "Monthly",
            "€12.99 / month",
            Some("Mon, 7 Dec · in 24 days"),
            None,
            2026
        )
    );
    assert_eq!(
        detail.timeline,
        months_with(|name| (Some(0), format!("{name}: Standard")))
    );
    assert_eq!(
        detail.plans,
        [PlanView {
            name: "Standard".into(),
            price: "€12.99 monthly".into(),
            when: "since 1 Jan 2026".into(),
        }]
    );
    assert_eq!(
        (
            detail.anv.as_str(),
            detail.reminder.as_str(),
            detail.rule.as_deref()
        ),
        ("No", "Off", Some("STREAMFLIX · another amount asks"))
    );
    let charge = |id: String, date: &str| ChargeView {
        id,
        date: date.into(),
        account: "Private".into(),
        amount: "€12.99".into(),
    };
    assert_eq!(
        detail.charges,
        [
            charge(nov.id, "Sat, 7 Nov"),
            charge(oct.id, "Wed, 7 Oct"),
            charge(sep.id, "Mon, 7 Sep"),
        ]
    );
    assert_eq!(
        detail.current_plan,
        "Standard · €12.99 monthly · since 1 Jan 2026"
    );
    assert_eq!(
        serde_json::to_value(&detail.form).unwrap(),
        json!({
            "name": "Streamflix",
            "tone": 1,
            "category": "Media",
            "active": true,
            "endedOn": null,
            "amount": "12.99",
            "currency": "EUR",
            "interval": "monthly",
            "start": "2026-01-01",
            "reminder": "off",
            "itemKey": null,
            "matchText": "STREAMFLIX",
            "exactOnly": false,
            "notes": "",
        })
    );
}

#[test]
fn the_detail_travels_with_camel_case_names() {
    let (_dir, db) = imported(&[]);
    let id = add(&db, &streamflix());

    let json = serde_json::to_value(detail_of(&db, &id)).unwrap();

    let mut keys: Vec<&str> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "amount",
            "anv",
            "charges",
            "currentPlan",
            "ended",
            "form",
            "id",
            "interval",
            "letter",
            "name",
            "next",
            "notes",
            "plans",
            "reminder",
            "rule",
            "timeline",
            "tone",
            "year"
        ]
    );
}

#[test]
fn a_subscription_for_anv_in_dollars_shows_the_item_euro_cost_reminder_and_rule() {
    let (_dir, db) = imported(&[month(10)]);
    let mut lumen = form("Lumen AI", "LUMEN AI", "24.00");
    lumen.currency = "USD".into();
    lumen.item_key = Some("books".into());
    lumen.reminder = Reminder::ThreeDays;
    let id = add(&db, &lumen);
    let item = rules::items(&db).unwrap().remove(0);

    let detail = detail_of(&db, &id);

    assert_eq!(
        (
            detail.interval.as_str(),
            detail.amount.as_str(),
            detail.next.as_deref(),
            detail.anv.as_str(),
            detail.reminder.as_str(),
            detail.rule.as_deref(),
        ),
        (
            "Monthly · USD 24.00",
            "€22.48 / month",
            Some("Tue, 10 Nov · 3 days ago"),
            "Yes · Books",
            "3 days before",
            Some("LUMEN AI · another amount asks"),
        )
    );
    assert_eq!(item.label, "Books");
    assert_eq!(detail.plans[0].price, "USD 24.00 monthly");
}

#[test]
fn the_rule_text_says_whether_another_amount_asks_or_only_the_exact_amount_counts() {
    let (_dir, db) = imported(&[]);
    for (exact_only, expected) in [
        (false, Some("STREAMFLIX · another amount asks")),
        (true, Some("STREAMFLIX · exact amount only")),
    ] {
        let mut new = streamflix();
        new.name = format!("Streamflix {exact_only}");
        new.exact_only = exact_only;
        let id = add(&db, &new);

        let detail = detail_of(&db, &id);

        assert_eq!(detail.rule.as_deref(), expected, "{exact_only}");
        assert_eq!(detail.form.exact_only, exact_only);
    }
}

#[test]
fn the_detail_has_no_rule_without_bank_text_and_its_next_charge_is_ahead() {
    let (_dir, db) = imported(&[]);
    let mut reminder_only = form("Reminder Club", "", "7.00");
    reminder_only.start = "2026-11-01".into();
    let mut matched = form("Matched Club", "MATCHED", "7.00");
    matched.start = "2026-11-01".into();
    let reminder_id = add(&db, &reminder_only);
    let matched_id = add(&db, &matched);

    let without = detail_of(&db, &reminder_id);
    let with = detail_of(&db, &matched_id);

    assert_eq!(
        (without.rule, without.next.as_deref()),
        (None, Some("Tue, 1 Dec · in 18 days"))
    );
    assert_eq!(
        (with.rule.as_deref(), with.next.as_deref()),
        (
            Some("MATCHED · another amount asks"),
            Some("Sun, 1 Nov · 12 days ago")
        )
    );
}

#[test]
fn the_detail_cuts_the_notes_into_plain_text_and_links() {
    let (_dir, db) = imported(&[]);
    let mut new = streamflix();
    new.notes = "Cancel at https://example.com/cancel, then wait.\nPaid by the family card.".into();
    let id = add(&db, &new);

    let detail = detail_of(&db, &id);

    let piece = |text: &str, link| NotePiece {
        text: text.into(),
        link,
    };
    assert_eq!(
        detail.notes,
        [
            piece("Cancel at ", false),
            piece("https://example.com/cancel", true),
            piece(", then wait.\nPaid by the family card.", false),
        ]
    );
    assert_eq!(
        serde_json::to_value(&detail.notes[1]).unwrap(),
        json!({ "text": "https://example.com/cancel", "link": true })
    );
}

#[test]
fn the_amount_names_the_interval() {
    let (_dir, db) = imported(&[]);
    for (interval, expected) in [
        (Interval::Monthly, "€12.99 / month"),
        (Interval::EveryTwoMonths, "€12.99 / 2 months"),
        (Interval::Quarterly, "€12.99 / quarter"),
        (Interval::Yearly, "€12.99 / year"),
    ] {
        let mut new = streamflix();
        new.name = format!("Streamflix {interval:?}");
        new.interval = interval;
        let id = add(&db, &new);

        assert_eq!(detail_of(&db, &id).amount, expected, "{interval:?}");
    }
}

#[test]
fn an_ended_subscription_has_no_next_charge_and_no_plan_in_the_months_after_its_end() {
    let (_dir, db) = imported(&[]);
    let id = add(&db, &streamflix());
    edit::set_ended(&db, &id, Some("2026-09-30"), NOW, Source::Ui).unwrap();

    let detail = detail_of(&db, &id);

    assert_eq!(detail.ended.as_deref(), Some("Ended 30 Sep 2026"));
    assert_eq!(detail.next, None);
    assert_eq!(
        detail.timeline[8],
        TimelineMonth {
            label: "S".into(),
            plan: Some(0),
            tip: "September: Standard".into()
        }
    );
    assert_eq!(
        detail.timeline[9],
        TimelineMonth {
            label: "O".into(),
            plan: None,
            tip: "October: no plan".into()
        }
    );
}

#[test]
fn plans_list_their_periods_and_the_timeline_follows_them() {
    let (_dir, db) = imported(&[]);
    let mut late = streamflix();
    late.start = "2026-03-01".into();
    let id = add(&db, &late);
    edit::change_plan(
        &db,
        &id,
        &plan_form("Premium", "15.99", "2026-10-01"),
        NOW,
        Source::Ui,
    )
    .unwrap();

    let detail = detail_of(&db, &id);

    assert_eq!(
        detail.plans,
        [
            PlanView {
                name: "Standard".into(),
                price: "€12.99 monthly".into(),
                when: "1 Mar – 30 Sep 2026".into(),
            },
            PlanView {
                name: "Premium".into(),
                price: "€15.99 monthly".into(),
                when: "since 1 Oct 2026".into(),
            },
        ]
    );
    assert_eq!(
        detail.timeline,
        months_with(|name| match name {
            "January" | "February" => (None, format!("{name}: no plan")),
            "March" | "April" | "May" | "June" | "July" | "August" | "September" => {
                (Some(0), format!("{name}: Standard"))
            }
            _ => (Some(1), format!("{name}: Premium")),
        })
    );
    assert_eq!(
        detail.current_plan,
        "Premium · €15.99 monthly · since 1 Oct 2026"
    );
    assert_eq!(
        (detail.form.amount.as_str(), detail.form.start.as_str()),
        ("15.99", "2026-10-01")
    );
}

fn plan_form_of(db: &Db, id: &str, from: Option<&TransactionRow>) -> AppResult<PlanForm> {
    plan_form_from(&book(db), id, from)
}

fn plan_form_from(book: &Book, id: &str, from: Option<&TransactionRow>) -> AppResult<PlanForm> {
    super::detail::plan_form(book, id, from, today(), &fmt())
}

#[test]
fn a_plan_form_without_a_line_starts_today_with_the_current_plans_price() {
    let (_dir, db) = imported(&[]);
    let mut quarterly = streamflix();
    quarterly.interval = Interval::Quarterly;
    let id = add(&db, &quarterly);

    let form = plan_form_of(&db, &id, None).unwrap();

    assert_eq!(
        form,
        PlanForm {
            name: String::new(),
            amount: "12.99".into(),
            currency: "EUR".into(),
            interval: Interval::Quarterly,
            start: "2026-11-13".into(),
        }
    );
}

#[test]
fn a_plan_form_from_a_line_starts_on_its_date_with_its_charge_in_the_plans_currency() {
    let (_dir, db) = imported(&[month(10)]);
    let mut lumen = form("Lumen AI", "LUMEN AI", "20.00");
    lumen.currency = "USD".into();
    let id = add(&db, &lumen);
    let charge = line_dated(&db, "2026-10-10", "LUMEN AI");

    let from_line = plan_form_of(&db, &id, Some(&charge)).unwrap();

    assert_eq!(
        from_line,
        PlanForm {
            name: String::new(),
            amount: "24.00".into(),
            currency: "USD".into(),
            interval: Interval::Monthly,
            start: "2026-10-10".into(),
        }
    );
}

#[test]
fn a_plan_form_from_a_line_in_another_currency_keeps_the_plans_price() {
    let (_dir, db) = imported(&[month(10)]);
    let id = add(&db, &streamflix());
    let charge = foreign(line_dated(&db, "2026-10-10", "LUMEN AI"), 2_400, "USD");

    let form = plan_form_of(&db, &id, Some(&charge)).unwrap();

    assert_eq!(
        (
            form.amount.as_str(),
            form.currency.as_str(),
            form.start.as_str()
        ),
        ("12.99", "EUR", "2026-10-10")
    );
}

#[test]
fn a_plan_form_of_an_unknown_subscription_is_not_found() {
    let (_dir, db) = imported(&[]);

    let result = plan_form_of(&db, "no-such-subscription", None);

    assert!(matches!(result, Err(AppError::NotFound(_))), "{result:?}");
}

#[test]
fn the_detail_of_an_unknown_subscription_is_not_found() {
    let (_dir, db) = imported(&[]);
    let items = rules::items(&db).unwrap();

    let result = detail(
        &book(&db),
        "no-such-subscription",
        &[],
        &items,
        today(),
        &fmt(),
    );

    assert!(matches!(result, Err(AppError::NotFound(_))), "{result:?}");
}
