use std::collections::HashMap;

use tempfile::TempDir;

use chrono::NaiveDate;

use super::details::{LineDetails, line_details};
use super::{
    PlanChanged, ReviewLine, ReviewQueue, Scope, decide, decide_as, key_of, queue, rule_term,
    title_of, undecided_by_account,
};
use crate::date::DateOrder;
use crate::db::{Db, Source, Written};
use crate::error::AppError;
use crate::rules::store::{self as rules_store, Action, DecisionRow, RuleRow};
use crate::settings::NumberFormat;
use crate::statements::import;
use crate::statements::import_tests::{
    october, open_with_accounts, open_with_accounts_and_year, set_year_state,
};
use crate::statements::line_filter::{AmountOp, DateOp, Direction, LineCondition, LineFilter};
use crate::statements::store::{self as statements, TransactionRow};
use crate::subscriptions::store as subscription_store;
use crate::taxyears::YearState;
use crate::test_support::demo::seed_if_empty;
use crate::test_support::statements::{Statement, StatementLine, demo_month};
use crate::test_support::subscriptions::{add as add_subscription, form as subscription_form};
use crate::test_support::temp_config_dir;

const NOW: i64 = 1_700_000_000;

fn september() -> Statement {
    demo_month(9, 2026, 9, 141_230)
}

fn november() -> Statement {
    demo_month(11, 2026, 11, 141_230)
}

fn import_all(db: &Db, dir: &TempDir, statements: &[Statement]) {
    for statement in statements {
        let pending = import::prepare(db, dir.path(), statement.pdf()).unwrap();
        import::commit(db, dir.path(), pending, NOW, Source::Import).unwrap();
    }
}

/// The demo accounts, an open 2026 year with item `books`, and the given statements imported without rules.
fn imported(statements: &[Statement]) -> (TempDir, Db) {
    let (dir, db) = open_with_accounts_and_year();
    import_all(&db, &dir, statements);
    (dir, db)
}

fn queue_of(db: &Db) -> ReviewQueue {
    queue(
        db,
        NumberFormat::DotDecimal,
        DateOrder::DayFirst,
        &Scope::default(),
    )
    .unwrap()
}

fn titles(queue: &ReviewQueue) -> Vec<&str> {
    queue.lines.iter().map(|l| l.title.as_str()).collect()
}

fn waiting<'a>(queue: &'a ReviewQueue, title: &str) -> Vec<&'a ReviewLine> {
    queue.lines.iter().filter(|l| l.title == title).collect()
}

fn all_lines(db: &Db) -> Vec<TransactionRow> {
    db.read(statements::all_transactions).unwrap()
}

/// The id of the line titled `title` that is value-dated in `month` of 2026.
fn line_id(db: &Db, title: &str, month: u32) -> String {
    all_lines(db)
        .into_iter()
        .find(|l| title_of(l) == title && l.value_date.starts_with(&format!("2026-{month:02}")))
        .unwrap_or_else(|| panic!("no line {title} in month {month}"))
        .id
}

fn decisions(db: &Db) -> HashMap<String, DecisionRow> {
    db.read(rules_store::decisions).unwrap()
}

fn rules(db: &Db) -> Vec<RuleRow> {
    db.read(rules_store::rules).unwrap()
}

fn decision_of(db: &Db, title: &str, month: u32) -> Option<DecisionRow> {
    decisions(db).remove(&line_id(db, title, month))
}

/// The id of a subscription whose text matches no demo line, so a hand decision can link to it.
fn hand_linked_subscription(db: &Db) -> String {
    let existing = db
        .read(subscription_store::subscriptions)
        .unwrap()
        .into_iter()
        .find(|s| s.name == "Hand Linked");
    match existing {
        Some(sub) => sub.id,
        None => add_subscription(
            db,
            &subscription_form("Hand Linked", "NO SUCH TEXT", "1.00"),
        ),
    }
}

fn decide_line(
    db: &Db,
    title: &str,
    month: u32,
    action: Action,
    item_key: Option<&str>,
    always: bool,
) -> Written {
    let subscription_id = (action == Action::Subscription).then(|| hand_linked_subscription(db));
    decide(
        db,
        &line_id(db, title, month),
        action,
        item_key.map(Into::into),
        subscription_id,
        always,
        NOW + 5,
        Source::Ui,
    )
    .unwrap()
}

fn invalid_field(result: Result<Written, AppError>) -> String {
    match result {
        Err(AppError::InvalidField { field, .. }) => field,
        other => panic!("expected an invalid field, got {other:?}"),
    }
}

fn written(label: &str, tables: &[&str]) -> Written {
    Written {
        label: label.into(),
        tables: tables.iter().map(|t| (*t).to_string()).collect(),
    }
}

fn row(text: &str, merchant: Option<&str>, counterparty: Option<&str>) -> TransactionRow {
    TransactionRow {
        id: "line-1".into(),
        statement_id: "statement-1".into(),
        account_id: "account-1".into(),
        page: 1,
        row: 1,
        value_date: "2026-10-07".into(),
        cents: -1_299,
        text: text.into(),
        extra: "[]".into(),
        counterparty: counterparty.map(Into::into),
        counterparty_iban: None,
        card_kind: None,
        card_date: None,
        card_time: None,
        merchant: merchant.map(Into::into),
        original_cents: None,
        original_currency: None,
        fx_fee: None,
        fx_rate: None,
        fx_date: None,
        transfer: false,
    }
}

/// The demo month plus two lines whose titles share the first word `ARGUS` and differ in the contract number
/// on the detail line.
fn with_contracts(month: u32) -> Statement {
    let mut statement = demo_month(month, 2026, month, 141_230);
    let day = |d| NaiveDate::from_ymd_opt(2026, month, d).unwrap();
    for (text, title, contract, d, cents) in [
        (
            "Praemie",
            "ARGUS VERSICHERUNG",
            "Vertrag 7788-1234",
            24,
            -4_500,
        ),
        ("Reise", "ARGUS REISE", "Vertrag 9900-5555", 25, -1_500),
    ] {
        statement.lines.push(StatementLine {
            text: format!("{text} {month:02}/2026"),
            extra: vec![title.into(), contract.into()],
            value_date: day(d),
            cents,
        });
    }
    statement
}

fn decide_with_term(
    db: &Db,
    title: &str,
    month: u32,
    action: Action,
    always: bool,
    term: Option<&str>,
) -> Result<Written, AppError> {
    let subscription_id = (action == Action::Subscription).then(|| hand_linked_subscription(db));
    decide_as(
        db,
        &line_id(db, title, month),
        action,
        None,
        subscription_id,
        always,
        term,
        NOW + 5,
        Source::Ui,
    )
}

fn term_error(result: Result<String, AppError>) -> (String, String) {
    match result {
        Err(AppError::InvalidField { field, message }) => (field, message),
        other => panic!("expected an invalid field, got {other:?}"),
    }
}

#[test]
fn a_title_is_the_merchant_then_the_counterparty_then_the_booking_text() {
    for (line, expected) in [
        (
            row("E-COMM", Some("STREAMFLIX WIEN 1010"), Some("Other")),
            "STREAMFLIX WIEN 1010",
        ),
        (
            row("Gehalt", None, Some("NORDWIND SOFTWARE GMBH")),
            "NORDWIND SOFTWARE GMBH",
        ),
        (row("Entgelt", None, None), "Entgelt"),
    ] {
        assert_eq!(title_of(&line), expected);
    }
}

#[test]
fn a_key_is_the_first_word_with_letters_in_upper_case_or_two_words_when_the_first_is_short() {
    for (title, expected) in [
        ("TANKSTELLE RHEIN LUSTENAU 6890", "TANKSTELLE"),
        ("DM DROGERIE MARKT", "DM DROGERIE"),
        ("cafe linde dornbirn", "CAFE"),
        ("12 Bakery Muster", "BAKERY"),
        ("DM", "DM"),
        ("123 456", "123 456"),
        ("  ", ""),
    ] {
        assert_eq!(key_of(title), expected, "{title:?}");
    }
}

#[test]
fn lines_without_a_decision_are_counted_per_account() {
    let (dir, db) = imported(&[october()]);
    assert_eq!(
        db.read(undecided_by_account).unwrap(),
        HashMap::from([("account-1".to_string(), 7)])
    );

    import_all(&db, &dir, &[september()]);
    decide_line(&db, "STREAMFLIX WIEN 1010", 10, Action::Ignore, None, false);

    assert_eq!(
        db.read(undecided_by_account).unwrap(),
        HashMap::from([("account-1".to_string(), 13)])
    );
}

#[test]
fn no_lines_means_nothing_is_counted() {
    let (_dir, db) = open_with_accounts();
    assert_eq!(db.read(undecided_by_account).unwrap(), HashMap::new());
}

#[test]
fn the_queue_lists_undecided_lines_newest_first() {
    let (_dir, db) = imported(&[october()]);

    let queue = queue_of(&db);

    assert_eq!(
        titles(&queue),
        [
            "CAFE LINDE DORNBIRN 6850",
            "BUCHHANDLUNG SEITENWEISE",
            "LUMEN AI SAN FRANCISCO",
            "STREAMFLIX WIEN 1010",
            "TANKSTELLE RHEIN LUSTENAU 6890",
            "HAUSVERWALTUNG MUSTER",
            "NORDWIND SOFTWARE GMBH",
        ]
    );
}

#[test]
fn a_queued_line_shows_its_account_date_amount_raw_text_and_key() {
    let (_dir, db) = imported(&[october()]);

    let queue = queue_of(&db);

    assert_eq!(
        waiting(&queue, "NORDWIND SOFTWARE GMBH"),
        [&ReviewLine {
            id: line_id(&db, "NORDWIND SOFTWARE GMBH", 10),
            account_name: "Private".into(),
            account_letter: "P".into(),
            account_tone: 0,
            date: "Thu, 1 Oct 2026".into(),
            title: "NORDWIND SOFTWARE GMBH".into(),
            amount: "+€2,850.00".into(),
            raw: "GEHALT 10/2026\nNORDWIND SOFTWARE GMBH\n260101000000001\nGEHALT 10/2026".into(),
            key: "NORDWIND".into(),
            suggestion: None,
            item_key: None,
            item_why: None,
            plan_changed: None,
        }]
    );
    let card = &waiting(&queue, "STREAMFLIX WIEN 1010")[0];
    assert_eq!(
        (card.date.as_str(), card.amount.as_str(), card.raw.as_str()),
        (
            "Wed, 7 Oct 2026",
            "−€12.99",
            "E-COMM 12,99 AT K1 06.10. 00:00\nSTREAMFLIX WIEN 1010 040"
        )
    );
}

#[test]
fn the_queue_follows_the_number_format_and_date_order() {
    let (_dir, db) = imported(&[october()]);

    let queue = queue(
        &db,
        NumberFormat::CommaDecimal,
        DateOrder::MonthFirst,
        &Scope::default(),
    )
    .unwrap();

    let line = &waiting(&queue, "NORDWIND SOFTWARE GMBH")[0];
    assert_eq!(
        (line.date.as_str(), line.amount.as_str()),
        ("Thu, Oct 1, 2026", "+€2.850,00")
    );
}

#[test]
fn the_queue_offers_the_items_of_the_open_year() {
    let (_dir, db) = imported(&[october()]);

    let keys: Vec<String> = queue_of(&db).items.into_iter().map(|i| i.key).collect();

    assert_eq!(keys, ["books"]);
}

#[test]
fn the_queue_offers_anv_subscription_and_ignore_and_only_subscription_makes_no_rule() {
    let (_dir, db) = imported(&[october()]);

    let actions = queue_of(&db).actions;

    assert_eq!(
        actions
            .iter()
            .map(|a| (a.action, a.label.as_str(), a.makes_rule))
            .collect::<Vec<_>>(),
        [
            (Action::Anv, "ANV", true),
            (Action::Subscription, "Subscription", false),
            (Action::Ignore, "Ignore", true),
        ]
    );
}

#[test]
fn the_missing_pick_message_of_anv_and_subscription_is_the_one_deciding_refuses_with() {
    let (_dir, db) = imported(&[october()]);
    let actions = queue_of(&db).actions;
    let id = line_id(&db, "STREAMFLIX WIEN 1010", 10);

    for (action, field) in [
        (Action::Anv, "review.item"),
        (Action::Subscription, "review.subscription"),
    ] {
        let result = decide(&db, &id, action, None, None, false, NOW, Source::Ui);

        let Err(AppError::InvalidField {
            field: got,
            message,
        }) = result
        else {
            panic!("expected an invalid field for {action:?}");
        };
        let offered = actions.iter().find(|a| a.action == action).unwrap();
        assert_eq!(got, field, "{action:?}");
        assert_eq!(
            offered.missing.as_deref(),
            Some(message.as_str()),
            "{action:?}"
        );
    }
    let ignore = actions.iter().find(|a| a.action == Action::Ignore).unwrap();
    assert_eq!(ignore.missing, None);
}

#[test]
fn the_actions_travel_with_camel_case_names() {
    let (_dir, db) = imported(&[]);

    let json = serde_json::to_value(&queue_of(&db).actions[1]).unwrap();

    assert_eq!(
        json,
        serde_json::json!({
            "action": "subscription",
            "label": "Subscription",
            "hint": "Recurring payment",
            "makesRule": false,
            "missing": "Choose the subscription it belongs to",
        })
    );
}

#[test]
fn without_a_tax_year_the_queue_has_no_items() {
    let (dir, db) = open_with_accounts();
    import_all(&db, &dir, &[october()]);

    assert_eq!(queue_of(&db).items, vec![]);
}

#[test]
fn lines_with_a_decision_leave_the_queue() {
    let (_dir, db) = imported(&[october()]);

    decide_line(&db, "STREAMFLIX WIEN 1010", 10, Action::Ignore, None, false);

    let queue = queue_of(&db);
    assert_eq!(queue.lines.len(), 6);
    assert!(waiting(&queue, "STREAMFLIX WIEN 1010").is_empty());
}

#[test]
fn a_line_suggests_the_action_and_item_of_the_newest_hand_decision_for_its_key() {
    let (_dir, db) = imported(&[september(), october(), november()]);
    decide_line(
        &db,
        "BUCHHANDLUNG SEITENWEISE",
        9,
        Action::Ignore,
        None,
        false,
    );
    decide_line(
        &db,
        "BUCHHANDLUNG SEITENWEISE",
        10,
        Action::Anv,
        Some("books"),
        false,
    );

    let queue = queue_of(&db);

    let line = &waiting(&queue, "BUCHHANDLUNG SEITENWEISE")[0];
    assert_eq!(line.id, line_id(&db, "BUCHHANDLUNG SEITENWEISE", 11));
    assert_eq!(line.suggestion, Some(Action::Anv));
    assert_eq!(line.item_key.as_deref(), Some("books"));
    assert_eq!(
        line.item_why.as_deref(),
        Some("last used for BUCHHANDLUNG SEITENWEISE")
    );
}

#[test]
fn a_suggestion_without_an_item_has_no_item_hint() {
    let (_dir, db) = imported(&[september(), october()]);
    decide_line(
        &db,
        "CAFE LINDE DORNBIRN 6850",
        9,
        Action::Ignore,
        None,
        false,
    );

    let queue = queue_of(&db);

    let line = &waiting(&queue, "CAFE LINDE DORNBIRN 6850")[0];
    assert_eq!(
        (
            line.suggestion,
            line.item_key.as_deref(),
            line.item_why.as_deref()
        ),
        (Some(Action::Ignore), None, None)
    );
}

#[test]
fn the_seeded_demo_keeps_only_the_cafe_and_clouddesk_lines_in_the_queue() {
    let dir = temp_config_dir();
    let db = Db::open(dir.path()).unwrap();
    seed_if_empty(
        &db,
        dir.path(),
        chrono::NaiveDate::from_ymd_opt(2026, 11, 13).unwrap(),
    )
    .unwrap();

    let queue = queue_of(&db);

    let mut distinct: Vec<&str> = titles(&queue);
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct, ["CAFE LINDE DORNBIRN 6850", "CLOUDDESK DUBLIN"]);
    assert_eq!(
        queue
            .subscriptions
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>(),
        ["Household insurance", "Lumen AI", "Streamflix"]
    );
}

#[test]
fn deciding_a_line_by_hand_stores_a_decision_without_a_rule() {
    let (_dir, db) = imported(&[october()]);

    let result = decide_line(&db, "STREAMFLIX WIEN 1010", 10, Action::Ignore, None, false);

    assert_eq!(
        result,
        written("Ignore: STREAMFLIX WIEN 1010", &["decisions"])
    );
    assert_eq!(
        decision_of(&db, "STREAMFLIX WIEN 1010", 10),
        Some(DecisionRow {
            id: line_id(&db, "STREAMFLIX WIEN 1010", 10),
            kind: Action::Ignore,
            item_key: None,
            subscription_id: None,
            document_id: None,
            rule_id: None,
            decided_at: NOW + 5,
        })
    );
    assert_eq!(rules(&db), vec![]);
}

#[test]
fn the_label_names_the_action_and_the_line() {
    let (_dir, db) = imported(&[october()]);

    for (title, action, item, label) in [
        (
            "BUCHHANDLUNG SEITENWEISE",
            Action::Anv,
            Some("books"),
            "ANV: BUCHHANDLUNG SEITENWEISE",
        ),
        (
            "STREAMFLIX WIEN 1010",
            Action::Subscription,
            None,
            "Subscription: STREAMFLIX WIEN 1010",
        ),
        (
            "CAFE LINDE DORNBIRN 6850",
            Action::Ignore,
            None,
            "Ignore: CAFE LINDE DORNBIRN 6850",
        ),
    ] {
        let result = decide_line(&db, title, 10, action, item, false);
        assert_eq!(result.label, label);
    }
}

#[test]
fn an_item_decision_keeps_its_item_and_any_other_action_drops_it() {
    let (_dir, db) = imported(&[october()]);

    decide_line(
        &db,
        "BUCHHANDLUNG SEITENWEISE",
        10,
        Action::Anv,
        Some("books"),
        false,
    );
    decide_line(
        &db,
        "CAFE LINDE DORNBIRN 6850",
        10,
        Action::Ignore,
        Some("books"),
        false,
    );
    decide_line(
        &db,
        "STREAMFLIX WIEN 1010",
        10,
        Action::Subscription,
        Some("books"),
        false,
    );

    let item = |title: &str| decision_of(&db, title, 10).and_then(|d| d.item_key);
    assert_eq!(item("BUCHHANDLUNG SEITENWEISE").as_deref(), Some("books"));
    assert_eq!(item("CAFE LINDE DORNBIRN 6850"), None);
    assert_eq!(item("STREAMFLIX WIEN 1010"), None);
}

#[test]
fn an_item_decision_needs_an_item_of_the_year() {
    let (_dir, db) = imported(&[october()]);
    let id = line_id(&db, "BUCHHANDLUNG SEITENWEISE", 10);

    for item in [None, Some("no-such-item".to_string()), Some(String::new())] {
        let result = decide(
            &db,
            &id,
            Action::Anv,
            item.clone(),
            None,
            true,
            NOW,
            Source::Ui,
        );
        assert_eq!(invalid_field(result), "review.item", "{item:?}");
    }

    assert_eq!(decisions(&db), HashMap::new());
    assert_eq!(rules(&db), vec![]);
}

const CLOSED_2026: &str = "Tax year 2026 is closed; reopen it to change what it counts";

fn line_on(db: &Db, title: &str, date: &str) -> String {
    all_lines(db)
        .into_iter()
        .find(|l| title_of(l) == title && l.value_date == date)
        .unwrap_or_else(|| panic!("no line {title} on {date}"))
        .id
}

fn assign_to_books(db: &Db, line_id: &str, always: bool) -> Result<Written, AppError> {
    decide(
        db,
        line_id,
        Action::Anv,
        Some("books".into()),
        None,
        always,
        NOW + 5,
        Source::Ui,
    )
}

fn closed_refusal(result: Result<Written, AppError>) -> String {
    match result {
        Err(AppError::InvalidInput(message)) => message,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn an_item_decision_on_a_line_of_a_closed_year_is_refused_and_stores_nothing() {
    let (_dir, db) = imported(&[october()]);
    set_year_state(&db, 2026, YearState::Closed);
    let id = line_id(&db, "STREAMFLIX WIEN 1010", 10);

    let message = closed_refusal(assign_to_books(&db, &id, false));

    assert_eq!(message, CLOSED_2026);
    assert_eq!(decisions(&db), HashMap::new());
}

#[test]
fn an_always_decision_on_a_line_of_a_closed_year_creates_no_rule() {
    let (_dir, db) = imported(&[october()]);
    set_year_state(&db, 2026, YearState::Closed);
    let id = line_id(&db, "STREAMFLIX WIEN 1010", 10);

    assert_eq!(closed_refusal(assign_to_books(&db, &id, true)), CLOSED_2026);

    assert_eq!(rules(&db), vec![]);
    assert_eq!(decisions(&db), HashMap::new());
}

#[test]
fn an_ignore_decision_on_a_line_of_a_closed_year_is_allowed() {
    let (_dir, db) = imported(&[october()]);
    set_year_state(&db, 2026, YearState::Closed);

    decide_line(&db, "STREAMFLIX WIEN 1010", 10, Action::Ignore, None, false);

    let decision = decision_of(&db, "STREAMFLIX WIEN 1010", 10).unwrap();
    assert_eq!(decision.kind, Action::Ignore);
}

#[test]
fn reopening_the_year_makes_an_item_decision_possible_again() {
    let (_dir, db) = imported(&[october()]);
    set_year_state(&db, 2026, YearState::Closed);
    let id = line_id(&db, "STREAMFLIX WIEN 1010", 10);
    assert!(assign_to_books(&db, &id, false).is_err());

    set_year_state(&db, 2026, YearState::Open);
    assign_to_books(&db, &id, false).unwrap();

    assert_eq!(decisions(&db)[&id].kind, Action::Anv);
}

#[test]
fn an_always_decision_applies_its_rule_to_open_years_only() {
    let (_dir, db) = imported(&[demo_month(12, 2025, 12, 141_230), october()]);
    set_year_state(&db, 2025, YearState::Closed);
    let october_line = line_on(&db, "STREAMFLIX WIEN 1010", "2026-10-07");

    assign_to_books(&db, &october_line, true).unwrap();

    assert_eq!(rules(&db).len(), 1);
    let decided: Vec<String> = decisions(&db).into_keys().collect();
    assert_eq!(decided, vec![october_line]);
}

#[test]
fn an_item_decision_made_before_its_year_closed_cannot_be_undone_until_it_reopens() {
    let (_dir, db) = imported(&[october()]);
    let id = line_id(&db, "STREAMFLIX WIEN 1010", 10);
    assign_to_books(&db, &id, false).unwrap();
    set_year_state(&db, 2026, YearState::Closed);

    assert_eq!(
        closed_refusal(db.undo().map(|undone| undone.unwrap())),
        CLOSED_2026
    );
    assert_eq!(decisions(&db)[&id].kind, Action::Anv);

    set_year_state(&db, 2026, YearState::Open);
    db.undo().unwrap().unwrap();

    assert_eq!(decisions(&db), HashMap::new());
}

#[test]
fn deciding_an_unknown_line_is_not_found() {
    let (_dir, db) = imported(&[october()]);

    let result = decide(
        &db,
        "no-such-line",
        Action::Ignore,
        None,
        None,
        false,
        NOW,
        Source::Ui,
    );

    assert!(matches!(result, Err(AppError::NotFound(_))), "{result:?}");
}

#[test]
fn a_hand_decision_replaces_the_decision_a_rule_made_and_undo_brings_it_back() {
    let (dir, db) = imported(&[september()]);
    decide_line(
        &db,
        "CAFE LINDE DORNBIRN 6850",
        9,
        Action::Ignore,
        None,
        true,
    );
    import_all(&db, &dir, &[october()]);
    let by_rule = decision_of(&db, "CAFE LINDE DORNBIRN 6850", 10).unwrap();
    assert!(!by_rule.by_hand());

    let result = decide_line(
        &db,
        "CAFE LINDE DORNBIRN 6850",
        10,
        Action::Subscription,
        None,
        false,
    );

    assert_eq!(result.tables, ["decisions"]);
    let now = decision_of(&db, "CAFE LINDE DORNBIRN 6850", 10).unwrap();
    assert_eq!((now.kind, now.rule_id), (Action::Subscription, None));

    db.undo().unwrap().unwrap();

    assert_eq!(
        decision_of(&db, "CAFE LINDE DORNBIRN 6850", 10),
        Some(by_rule)
    );
}

/// Like `imported`, with a second item `tools` next to `books` in the open 2026 year.
fn imported_with_two_items(statements: &[Statement]) -> (TempDir, Db) {
    use crate::db::{Change, Op};
    use crate::taxyears::{self, TaxYearRow};
    use crate::test_support::rules::{minimal_rules, rules_text, set};
    let (dir, db) = open_with_accounts();
    let mut rules = minimal_rules(2026);
    set(
        &mut rules,
        "/items",
        serde_json::json!([
            { "key": "books", "kz": "720", "name": "Books", "section": "main", "kind": "documents" },
            { "key": "tools", "kz": "721", "name": "Tools", "section": "main", "kind": "documents" }
        ]),
    );
    let year = TaxYearRow::new(2026, "2026 v1".into(), rules_text(&rules), 1);
    db.write(
        Op::new(
            "Add year",
            vec![Change::insert(taxyears::TABLE, &year).unwrap()],
        ),
        Source::App,
    )
    .unwrap();
    import_all(&db, &dir, statements);
    (dir, db)
}

fn redecide(db: &Db, id: &str, action: Action, item: Option<&str>) -> Result<Written, AppError> {
    decide(
        db,
        id,
        action,
        item.map(Into::into),
        None,
        false,
        NOW + 9,
        Source::Ui,
    )
}

#[test]
fn deciding_an_anv_line_again_as_ignore_replaces_the_decision_in_one_undoable_step() {
    let (_dir, db) = imported_with_two_items(&[october()]);
    let id = line_id(&db, "STREAMFLIX WIEN 1010", 10);
    redecide(&db, &id, Action::Anv, Some("books")).unwrap();
    let anv = decisions(&db)[&id].clone();

    let result = redecide(&db, &id, Action::Ignore, None).unwrap();

    assert_eq!(result.tables, ["decisions"]);
    let now = &decisions(&db)[&id];
    assert_eq!((now.kind, now.item_key.as_deref()), (Action::Ignore, None));
    assert_eq!(decisions(&db).len(), 1);

    db.undo().unwrap().unwrap();

    assert_eq!(decisions(&db)[&id], anv);
}

#[test]
fn deciding_an_anv_line_again_with_another_item_replaces_the_item_and_undo_restores_the_first() {
    let (_dir, db) = imported_with_two_items(&[october()]);
    let id = line_id(&db, "STREAMFLIX WIEN 1010", 10);
    redecide(&db, &id, Action::Anv, Some("books")).unwrap();
    let books = decisions(&db)[&id].clone();

    redecide(&db, &id, Action::Anv, Some("tools")).unwrap();

    let now = &decisions(&db)[&id];
    assert_eq!(
        (now.kind, now.item_key.as_deref()),
        (Action::Anv, Some("tools"))
    );
    assert_eq!(decisions(&db).len(), 1);

    db.undo().unwrap().unwrap();

    assert_eq!(decisions(&db)[&id], books);
}

#[test]
fn a_line_of_a_closed_year_cannot_be_decided_again() {
    for (action, item) in [(Action::Ignore, None), (Action::Anv, Some("tools"))] {
        let (_dir, db) = imported_with_two_items(&[october()]);
        let id = line_id(&db, "STREAMFLIX WIEN 1010", 10);
        redecide(&db, &id, Action::Anv, Some("books")).unwrap();
        let anv = decisions(&db)[&id].clone();
        set_year_state(&db, 2026, YearState::Closed);

        let message = closed_refusal(redecide(&db, &id, action, item));

        assert_eq!(message, CLOSED_2026, "{action:?}");
        assert_eq!(decisions(&db)[&id], anv, "{action:?}");
    }
}

#[test]
fn always_adds_a_rule_for_the_key_and_applies_it_to_the_other_undecided_lines() {
    let (_dir, db) = imported(&[september(), october()]);

    let result = decide_line(&db, "STREAMFLIX WIEN 1010", 10, Action::Ignore, None, true);

    assert_eq!(
        result,
        written(
            "Ignore: STREAMFLIX WIEN 1010 · rule created",
            &["decisions", "rules"]
        )
    );
    let rule = rules(&db).pop().unwrap();
    assert_eq!(
        (
            rule.tokens(),
            rule.action,
            rule.item_key.clone(),
            rule.position,
            rule.created_at
        ),
        (
            vec!["STREAMFLIX".to_string()],
            Action::Ignore,
            None,
            0,
            NOW + 5
        )
    );
    let earlier = decision_of(&db, "STREAMFLIX WIEN 1010", 9).unwrap();
    assert_eq!(
        (earlier.kind, earlier.rule_id, earlier.decided_at),
        (Action::Ignore, Some(rule.id.clone()), NOW + 5)
    );
    let decided = decision_of(&db, "STREAMFLIX WIEN 1010", 10).unwrap();
    assert_eq!((decided.kind, decided.rule_id), (Action::Ignore, None));
    assert_eq!(decision_of(&db, "LUMEN AI SAN FRANCISCO", 9), None);
}

#[test]
fn an_item_rule_carries_its_item_to_the_lines_it_decides() {
    let (_dir, db) = imported(&[september(), october()]);

    decide_line(
        &db,
        "BUCHHANDLUNG SEITENWEISE",
        10,
        Action::Anv,
        Some("books"),
        true,
    );

    let rule = rules(&db).pop().unwrap();
    assert_eq!(rule.item_key.as_deref(), Some("books"));
    let other = decision_of(&db, "BUCHHANDLUNG SEITENWEISE", 9).unwrap();
    assert_eq!(
        (other.kind, other.item_key, other.rule_id),
        (Action::Anv, Some("books".into()), Some(rule.id))
    );
}

#[test]
fn always_leaves_the_hand_decisions_of_other_lines_alone() {
    let (_dir, db) = imported(&[september(), october()]);
    decide_line(
        &db,
        "STREAMFLIX WIEN 1010",
        9,
        Action::Subscription,
        None,
        false,
    );
    let before = decision_of(&db, "STREAMFLIX WIEN 1010", 9);

    decide_line(&db, "STREAMFLIX WIEN 1010", 10, Action::Ignore, None, true);

    assert_eq!(decision_of(&db, "STREAMFLIX WIEN 1010", 9), before);
}

#[test]
fn a_new_rule_runs_after_the_existing_ones() {
    let (_dir, db) = imported(&[october()]);
    decide_line(&db, "STREAMFLIX WIEN 1010", 10, Action::Ignore, None, true);

    decide_line(
        &db,
        "CAFE LINDE DORNBIRN 6850",
        10,
        Action::Ignore,
        None,
        true,
    );

    let positions: Vec<(i64, Vec<String>)> = rules(&db)
        .iter()
        .map(|r| (r.position, r.tokens()))
        .collect();
    assert_eq!(
        positions,
        [
            (0, vec!["STREAMFLIX".to_string()]),
            (1, vec!["CAFE".to_string()])
        ]
    );
}

#[test]
fn undoing_a_decision_with_a_rule_reverts_the_decision_the_rule_and_its_lines_in_one_step() {
    let (_dir, db) = imported(&[september(), october()]);

    decide_line(&db, "STREAMFLIX WIEN 1010", 10, Action::Ignore, None, true);
    let undone = db.undo().unwrap().unwrap();

    assert_eq!(undone.label, "Ignore: STREAMFLIX WIEN 1010 · rule created");
    assert_eq!(rules(&db), vec![]);
    assert_eq!(decisions(&db), HashMap::new());
    assert_eq!(queue_of(&db).lines.len(), 14);
}

#[test]
fn a_subscription_decision_needs_an_existing_subscription() {
    let (_dir, db) = imported(&[october()]);
    let id = line_id(&db, "STREAMFLIX WIEN 1010", 10);

    for subscription in [
        None,
        Some("no-such-subscription".to_string()),
        Some(String::new()),
    ] {
        let result = decide(
            &db,
            &id,
            Action::Subscription,
            None,
            subscription.clone(),
            false,
            NOW,
            Source::Ui,
        );
        assert_eq!(
            invalid_field(result),
            "review.subscription",
            "{subscription:?}"
        );
    }

    assert_eq!(decisions(&db), HashMap::new());
}

#[test]
fn a_subscription_decision_links_the_line_and_never_creates_a_rule() {
    let (_dir, db) = imported(&[september(), october()]);
    let subscription_id = hand_linked_subscription(&db);

    let result = decide(
        &db,
        &line_id(&db, "STREAMFLIX WIEN 1010", 10),
        Action::Subscription,
        None,
        Some(subscription_id.clone()),
        true,
        NOW + 5,
        Source::Ui,
    )
    .unwrap();

    assert_eq!(
        result,
        written("Subscription: STREAMFLIX WIEN 1010", &["decisions"])
    );
    assert_eq!(
        decision_of(&db, "STREAMFLIX WIEN 1010", 10),
        Some(DecisionRow {
            id: line_id(&db, "STREAMFLIX WIEN 1010", 10),
            kind: Action::Subscription,
            item_key: None,
            subscription_id: Some(subscription_id),
            document_id: None,
            rule_id: None,
            decided_at: NOW + 5,
        })
    );
    assert_eq!(rules(&db), vec![]);
    assert_eq!(decision_of(&db, "STREAMFLIX WIEN 1010", 9), None);
}

#[test]
fn a_decision_other_than_subscription_links_no_subscription() {
    let (_dir, db) = imported(&[october()]);
    let subscription_id = hand_linked_subscription(&db);

    decide(
        &db,
        &line_id(&db, "CAFE LINDE DORNBIRN 6850", 10),
        Action::Ignore,
        None,
        Some(subscription_id),
        false,
        NOW,
        Source::Ui,
    )
    .unwrap();

    let decision = decision_of(&db, "CAFE LINDE DORNBIRN 6850", 10).unwrap();
    assert_eq!(decision.subscription_id, None);
}

#[test]
fn the_queue_offers_only_active_subscriptions() {
    let (_dir, db) = imported(&[october()]);
    let mut ended = subscription_form("Tonfeld Audiobooks", "TONFELD", "9.95");
    ended.active = false;
    ended.ended_on = Some("2026-06-30".into());
    add_subscription(&db, &ended);
    add_subscription(
        &db,
        &subscription_form("Streamflix", "NO SUCH TEXT", "12.99"),
    );

    let options: Vec<_> = queue_of(&db)
        .subscriptions
        .into_iter()
        .map(|s| (s.name, s.letter, s.tone))
        .collect();

    assert_eq!(options, [("Streamflix".to_string(), "S".to_string(), 1)]);
}

#[test]
fn a_line_matching_a_subscription_at_another_amount_asks_whether_the_plan_changed() {
    let (_dir, db) = imported(&[october()]);
    let mut form = subscription_form("Lumen AI", "LUMEN AI", "20.00");
    form.currency = "USD".into();
    let id = add_subscription(&db, &form);

    let queue = queue_of(&db);

    let lumen = &waiting(&queue, "LUMEN AI SAN FRANCISCO")[0];
    assert_eq!(
        lumen.plan_changed,
        Some(PlanChanged {
            subscription_id: id,
            name: "Lumen AI".into(),
            text: "Lumen AI usually charges USD 20.00; this charge is USD 24.00.".into(),
            amount: "24.00".into(),
            currency: "USD".into(),
            date: "2026-10-10".into(),
        })
    );
    assert_eq!(
        waiting(&queue, "CAFE LINDE DORNBIRN 6850")[0].plan_changed,
        None
    );
}

#[test]
fn an_exact_only_subscription_does_not_ask_about_another_amount() {
    let (_dir, db) = imported(&[october()]);
    let mut form = subscription_form("Lumen AI", "LUMEN AI", "20.00");
    form.currency = "USD".into();
    form.exact_only = true;
    add_subscription(&db, &form);

    let queue = queue_of(&db);

    assert_eq!(
        waiting(&queue, "LUMEN AI SAN FRANCISCO")[0].plan_changed,
        None
    );
}

#[test]
fn a_line_a_month_after_a_hand_linked_one_off_still_asks_about_the_plan() {
    let (_dir, db) = imported(&[september(), october()]);
    let mut form = subscription_form("Lumen AI", "LUMEN AI", "20.00");
    form.currency = "USD".into();
    let id = add_subscription(&db, &form);
    decide(
        &db,
        &line_id(&db, "LUMEN AI SAN FRANCISCO", 9),
        Action::Subscription,
        None,
        Some(id.clone()),
        false,
        NOW + 5,
        Source::Ui,
    )
    .unwrap();

    let queue = queue_of(&db);

    let asked = &waiting(&queue, "LUMEN AI SAN FRANCISCO");
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0]
            .plan_changed
            .as_ref()
            .map(|p| p.subscription_id.as_str()),
        Some(id.as_str())
    );
}

#[test]
fn a_rule_term_is_the_title_key_without_a_selection_and_the_selection_cleaned_up_with_one() {
    let line = row("E-COMM", Some("STREAMFLIX WIEN 1010"), None);

    for (term, expected) in [
        (None, "STREAMFLIX"),
        (Some("wien 1010"), "WIEN 1010"),
        (Some("  wien \n  1010 "), "WIEN 1010"),
        (Some("e-comm"), "E-COMM"),
    ] {
        assert_eq!(rule_term(&line, term).unwrap(), expected, "{term:?}");
    }
}

#[test]
fn a_rule_term_must_have_three_characters_and_appear_in_the_line() {
    let line = row("E-COMM", Some("STREAMFLIX WIEN 1010"), None);

    assert_eq!(
        term_error(rule_term(&line, Some(" ab "))),
        (
            "review.term".to_string(),
            "Select at least 3 characters".to_string()
        )
    );
    assert_eq!(
        term_error(rule_term(&line, Some("no such"))),
        (
            "review.term".to_string(),
            "“NO SUCH” isn't in this line".to_string()
        )
    );
}

#[test]
fn always_with_a_term_from_a_detail_line_decides_only_the_lines_containing_it() {
    let (_dir, db) = imported(&[with_contracts(9), with_contracts(10)]);

    let result = decide_with_term(
        &db,
        "ARGUS VERSICHERUNG",
        10,
        Action::Ignore,
        true,
        Some("7788-1234"),
    )
    .unwrap();

    assert_eq!(
        result,
        written(
            "Ignore: ARGUS VERSICHERUNG · rule created",
            &["decisions", "rules"]
        )
    );
    let rule = rules(&db).pop().unwrap();
    assert_eq!(rule.tokens(), ["7788-1234".to_string()]);
    let earlier = decision_of(&db, "ARGUS VERSICHERUNG", 9).unwrap();
    assert_eq!(
        (earlier.kind, earlier.rule_id),
        (Action::Ignore, Some(rule.id))
    );
    assert_eq!(decision_of(&db, "ARGUS REISE", 9), None);
    assert_eq!(decision_of(&db, "ARGUS REISE", 10), None);
}

#[test]
fn always_without_a_term_matches_the_first_word_and_decides_the_lines_sharing_it() {
    let (_dir, db) = imported(&[with_contracts(10)]);

    decide_with_term(&db, "ARGUS VERSICHERUNG", 10, Action::Ignore, true, None).unwrap();

    assert_eq!(rules(&db).pop().unwrap().tokens(), ["ARGUS".to_string()]);
    assert_eq!(
        decision_of(&db, "ARGUS REISE", 10).map(|d| d.kind),
        Some(Action::Ignore)
    );
}

#[test]
fn a_term_is_collapsed_and_upper_cased_before_it_becomes_the_rule() {
    let (_dir, db) = imported(&[with_contracts(10)]);

    decide_with_term(
        &db,
        "ARGUS VERSICHERUNG",
        10,
        Action::Ignore,
        true,
        Some("  vertrag   7788-1234 "),
    )
    .unwrap();

    assert_eq!(
        rules(&db).pop().unwrap().tokens(),
        ["VERTRAG 7788-1234".to_string()]
    );
}

#[test]
fn a_too_short_term_or_one_not_in_the_line_is_refused_and_writes_nothing() {
    let (_dir, db) = imported(&[with_contracts(10)]);

    for term in ["  ab ", "", "9900-5555", "no such text"] {
        let result = decide_with_term(
            &db,
            "ARGUS VERSICHERUNG",
            10,
            Action::Ignore,
            true,
            Some(term),
        );
        assert_eq!(invalid_field(result), "review.term", "{term:?}");
    }

    assert_eq!(decisions(&db), HashMap::new());
    assert_eq!(rules(&db), vec![]);
}

#[test]
fn a_term_without_always_is_ignored() {
    let (_dir, db) = imported(&[with_contracts(10)]);

    let result = decide_with_term(
        &db,
        "ARGUS VERSICHERUNG",
        10,
        Action::Ignore,
        false,
        Some("no such text"),
    )
    .unwrap();

    assert_eq!(
        result,
        written("Ignore: ARGUS VERSICHERUNG", &["decisions"])
    );
    assert_eq!(rules(&db), vec![]);
}

#[test]
fn a_subscription_decision_with_always_and_a_term_still_makes_no_rule() {
    let (_dir, db) = imported(&[with_contracts(9), with_contracts(10)]);

    let result = decide_with_term(
        &db,
        "ARGUS VERSICHERUNG",
        10,
        Action::Subscription,
        true,
        Some("7788-1234"),
    )
    .unwrap();

    assert_eq!(
        result,
        written("Subscription: ARGUS VERSICHERUNG", &["decisions"])
    );
    assert_eq!(rules(&db), vec![]);
    assert_eq!(decision_of(&db, "ARGUS VERSICHERUNG", 9), None);
}

fn queue_for(db: &Db, account: Option<&str>) -> ReviewQueue {
    queue(
        db,
        NumberFormat::DotDecimal,
        DateOrder::DayFirst,
        &Scope::account(account),
    )
    .unwrap()
}

/// The statement as the Household account (`account-2`) printed it, cut to its first `lines` lines.
fn household(mut statement: Statement, lines: usize) -> Statement {
    statement.iban = "AT94 1999 9000 0000 0002".into();
    statement.lines.truncate(lines);
    statement
}

/// The statement as the Business account (`account-3`) printed it, cut to its first line.
fn business(mut statement: Statement) -> Statement {
    statement.iban = "AT67 1999 9000 0000 0003".into();
    statement.lines.truncate(1);
    statement
}

fn account_names(queue: &ReviewQueue) -> Vec<&str> {
    queue.accounts.iter().map(|a| a.name.as_str()).collect()
}

#[test]
fn narrowed_to_an_account_the_queue_lists_only_its_waiting_lines_newest_first() {
    let (_dir, db) = imported(&[october(), household(september(), 2)]);

    let queue = queue_for(&db, Some("account-1"));

    assert_eq!(
        titles(&queue),
        [
            "CAFE LINDE DORNBIRN 6850",
            "BUCHHANDLUNG SEITENWEISE",
            "LUMEN AI SAN FRANCISCO",
            "STREAMFLIX WIEN 1010",
            "TANKSTELLE RHEIN LUSTENAU 6890",
            "HAUSVERWALTUNG MUSTER",
            "NORDWIND SOFTWARE GMBH",
        ]
    );
    assert!(queue.lines.iter().all(|l| l.account_name == "Private"));

    let household_queue = queue_for(&db, Some("account-2"));
    assert_eq!(
        titles(&household_queue),
        ["HAUSVERWALTUNG MUSTER", "NORDWIND SOFTWARE GMBH"]
    );
    assert!(
        household_queue
            .lines
            .iter()
            .all(|l| l.account_name == "Household")
    );
}

#[test]
fn elsewhere_counts_the_other_accounts_waiting_lines_only_while_narrowed() {
    let (_dir, db) = imported(&[october(), household(september(), 2)]);

    for (account, expected) in [
        (None, 0),
        (Some("account-1"), 2),
        (Some("account-2"), 7),
        (Some("account-3"), 9),
    ] {
        assert_eq!(queue_for(&db, account).elsewhere, expected, "{account:?}");
    }
}

#[test]
fn elsewhere_does_not_count_decided_lines() {
    let (_dir, db) = imported(&[october(), household(september(), 2)]);
    decide_line(
        &db,
        "NORDWIND SOFTWARE GMBH",
        9,
        Action::Ignore,
        None,
        false,
    );

    assert_eq!(queue_for(&db, Some("account-1")).elsewhere, 1);
}

#[test]
fn the_accounts_are_those_with_waiting_lines_in_the_account_list_order() {
    let (_dir, db) = imported(&[business(september()), october()]);

    let queue = queue_for(&db, None);

    assert_eq!(account_names(&queue), ["Private", "Business"]);
    assert_eq!(
        queue
            .accounts
            .iter()
            .map(|a| a.id.as_str())
            .collect::<Vec<_>>(),
        ["account-1", "account-3"]
    );
}

#[test]
fn an_account_whose_lines_are_all_decided_is_left_out_unless_it_is_the_chosen_one() {
    let (_dir, db) = imported(&[october(), household(september(), 1)]);
    decide_line(
        &db,
        "NORDWIND SOFTWARE GMBH",
        9,
        Action::Ignore,
        None,
        false,
    );

    assert_eq!(account_names(&queue_for(&db, None)), ["Private"]);
    assert_eq!(
        account_names(&queue_for(&db, Some("account-1"))),
        ["Private"]
    );

    let chosen = queue_for(&db, Some("account-2"));
    assert_eq!(account_names(&chosen), ["Private", "Household"]);
    assert_eq!(chosen.lines, vec![]);
    assert_eq!(chosen.elsewhere, 7);
}

#[test]
fn without_an_account_all_waiting_lines_are_listed() {
    let (_dir, db) = imported(&[october(), household(september(), 2)]);

    let queue = queue_for(&db, None);

    assert_eq!(queue.lines.len(), 9);
    assert_eq!(account_names(&queue), ["Private", "Household"]);
    assert_eq!(queue.elsewhere, 0);
}

#[test]
fn the_review_accounts_travel_with_camel_case_names() {
    let (_dir, db) = imported(&[october()]);

    let json = serde_json::to_value(queue_for(&db, None)).unwrap();

    assert_eq!(
        json["accounts"],
        serde_json::json!([{ "id": "account-1", "name": "Private" }])
    );
    assert_eq!(json["elsewhere"], serde_json::json!(0));
}

fn december_2025() -> Statement {
    demo_month(12, 2025, 12, 141_230)
}

fn queue_in(db: &Db, scope: &Scope) -> ReviewQueue {
    queue(db, NumberFormat::DotDecimal, DateOrder::DayFirst, scope).unwrap()
}

#[test]
fn lines_before_the_first_tax_year_are_not_queued_nor_counted_elsewhere() {
    let (_dir, db) = imported(&[december_2025(), october()]);

    for scope in [Scope::default(), Scope::account(Some("account-1"))] {
        let queue = queue_in(&db, &scope);

        assert_eq!(queue.lines.len(), 7);
        assert!(
            queue.lines.iter().all(|l| !l.date.ends_with("2025")),
            "{:?}",
            scope.account
        );
        assert_eq!(queue.elsewhere, 0, "{:?}", scope.account);
    }
}

#[test]
fn an_account_with_only_lines_before_the_first_tax_year_is_not_listed_for_them() {
    let (_dir, db) = imported(&[household(december_2025(), 2), business(october())]);

    let queue = queue_for(&db, None);

    assert_eq!(account_names(&queue), ["Business"]);
    assert_eq!(titles(&queue), ["NORDWIND SOFTWARE GMBH"]);
}

#[test]
fn the_first_day_of_the_first_tax_year_is_still_queued() {
    let (_dir, db) = imported(&[demo_month(1, 2026, 1, 141_230)]);

    let queue = queue_of(&db);

    assert!(titles(&queue).contains(&"NORDWIND SOFTWARE GMBH"));
    assert_eq!(queue.lines.len(), 7);
}

#[test]
fn every_line_is_queued_when_no_tax_year_exists() {
    let (dir, db) = open_with_accounts();
    import_all(&db, &dir, &[december_2025(), october()]);

    assert_eq!(queue_of(&db).lines.len(), 14);
}

#[test]
fn waiting_lines_before_the_first_tax_year_are_not_counted_per_account() {
    let (dir, db) = imported(&[october()]);
    import_all(&db, &dir, &[household(december_2025(), 2)]);

    assert_eq!(
        db.read(undecided_by_account).unwrap(),
        HashMap::from([("account-1".to_string(), 7)])
    );
}

#[test]
fn an_account_with_only_older_waiting_lines_has_no_count() {
    let (_dir, db) = imported(&[december_2025()]);

    assert_eq!(db.read(undecided_by_account).unwrap(), HashMap::new());
}

fn scope_with_query(query: &str) -> Scope {
    Scope {
        query: query.into(),
        ..Scope::default()
    }
}

#[test]
fn the_query_narrows_the_queue_by_merchant_counterparty_and_booking_text_ignoring_case_and_accents()
{
    let (_dir, db) = imported(&[october()]);

    for (query, expected) in [
        ("streamflix", vec!["STREAMFLIX WIEN 1010"]),
        ("  Nordwind ", vec!["NORDWIND SOFTWARE GMBH"]),
        ("miete", vec!["HAUSVERWALTUNG MUSTER"]),
        ("café linde", vec!["CAFE LINDE DORNBIRN 6850"]),
        ("no such text", vec![]),
    ] {
        let queue = queue_in(&db, &scope_with_query(query));

        assert_eq!(titles(&queue), expected, "{query:?}");
        assert_eq!(queue.elsewhere, 7 - expected.len() as u32, "{query:?}");
    }
}

#[test]
fn an_empty_query_keeps_every_waiting_line() {
    let (_dir, db) = imported(&[october()]);

    let queue = queue_in(&db, &scope_with_query("   "));

    assert_eq!(queue.lines.len(), 7);
    assert_eq!(queue.elsewhere, 0);
}

fn scope_with_conditions(conditions: Vec<LineCondition>) -> Scope {
    Scope {
        filter: LineFilter {
            open: false,
            conditions,
        },
        today: NaiveDate::from_ymd_opt(2026, 10, 7).unwrap(),
        ..Scope::default()
    }
}

#[test]
fn filter_conditions_narrow_the_queue_and_the_rest_counts_elsewhere() {
    let (_dir, db) = imported(&[october()]);
    let date = |op, value: &str| LineCondition::Date {
        op,
        value: value.into(),
    };

    for (condition, expected) in [
        (
            LineCondition::Amount {
                op: AmountOp::Above,
                value: "50".into(),
            },
            vec![
                "TANKSTELLE RHEIN LUSTENAU 6890",
                "HAUSVERWALTUNG MUSTER",
                "NORDWIND SOFTWARE GMBH",
            ],
        ),
        (
            LineCondition::Direction {
                value: Direction::Incoming,
            },
            vec!["NORDWIND SOFTWARE GMBH"],
        ),
        (
            date(DateOp::Before, "2026-10-04"),
            vec!["HAUSVERWALTUNG MUSTER", "NORDWIND SOFTWARE GMBH"],
        ),
        (
            date(DateOp::After, "2026-10-14"),
            vec!["CAFE LINDE DORNBIRN 6850"],
        ),
        (
            date(DateOp::LastDays, "3"),
            vec!["STREAMFLIX WIEN 1010", "TANKSTELLE RHEIN LUSTENAU 6890"],
        ),
    ] {
        let queue = queue_in(&db, &scope_with_conditions(vec![condition.clone()]));

        assert_eq!(titles(&queue), expected, "{condition:?}");
        assert_eq!(queue.elsewhere, 7 - expected.len() as u32, "{condition:?}");
    }
}

#[test]
fn every_condition_must_hold_for_a_line_to_stay_in_the_queue() {
    let (_dir, db) = imported(&[october()]);
    let scope = scope_with_conditions(vec![
        LineCondition::Amount {
            op: AmountOp::Above,
            value: "50".into(),
        },
        LineCondition::Direction {
            value: Direction::Outgoing,
        },
    ]);

    let queue = queue_in(&db, &scope);

    assert_eq!(
        titles(&queue),
        ["TANKSTELLE RHEIN LUSTENAU 6890", "HAUSVERWALTUNG MUSTER"]
    );
    assert_eq!(queue.elsewhere, 5);
}

#[test]
fn the_account_the_query_and_the_filter_narrow_together() {
    let (_dir, db) = imported(&[october(), household(september(), 2)]);
    let scope = Scope {
        account: Some("account-1".into()),
        query: "nordwind".into(),
        ..scope_with_conditions(vec![LineCondition::Direction {
            value: Direction::Incoming,
        }])
    };

    let queue = queue_in(&db, &scope);

    assert_eq!(titles(&queue), ["NORDWIND SOFTWARE GMBH"]);
    assert!(queue.lines.iter().all(|l| l.account_name == "Private"));
    assert_eq!(queue.elsewhere, 8);
}

#[test]
fn a_scope_of_an_account_alone_keeps_that_accounts_lines_whatever_their_text() {
    let (_dir, db) = imported(&[october(), household(september(), 2)]);

    let queue = queue_in(&db, &Scope::account(Some("account-2")));

    assert_eq!(
        titles(&queue),
        ["HAUSVERWALTUNG MUSTER", "NORDWIND SOFTWARE GMBH"]
    );
    assert_eq!(queue.elsewhere, 7);
}

fn details_of(db: &Db, id: &str) -> Result<LineDetails, AppError> {
    line_details(db, id, NumberFormat::DotDecimal, DateOrder::DayFirst)
}

#[test]
fn line_details_show_the_account_date_title_amount_and_raw_text_of_a_line() {
    let (_dir, db) = imported(&[october()]);

    let details = details_of(&db, &line_id(&db, "NORDWIND SOFTWARE GMBH", 10)).unwrap();

    assert_eq!(
        details,
        LineDetails {
            account_name: "Private".into(),
            account_letter: "P".into(),
            account_tone: 0,
            date: "Thu, 1 Oct 2026".into(),
            title: "NORDWIND SOFTWARE GMBH".into(),
            amount: "+€2,850.00".into(),
            original: None,
            raw: "GEHALT 10/2026\nNORDWIND SOFTWARE GMBH\n260101000000001\nGEHALT 10/2026".into(),
        }
    );
}

#[test]
fn line_details_show_the_foreign_amount_of_a_card_payment() {
    let (_dir, db) = imported(&[october()]);

    let details = details_of(&db, &line_id(&db, "LUMEN AI SAN FRANCISCO", 10)).unwrap();

    assert_eq!(details.original.as_deref(), Some("USD 24.00"));
}

#[test]
fn line_details_follow_the_number_format_and_date_order() {
    let (_dir, db) = imported(&[october()]);

    let details = line_details(
        &db,
        &line_id(&db, "NORDWIND SOFTWARE GMBH", 10),
        NumberFormat::CommaDecimal,
        DateOrder::MonthFirst,
    )
    .unwrap();

    assert_eq!(
        (details.date.as_str(), details.amount.as_str()),
        ("Thu, Oct 1, 2026", "+€2.850,00")
    );
}

#[test]
fn line_details_raw_text_matches_the_queue_and_still_works_once_the_line_is_decided() {
    let (_dir, db) = imported(&[october()]);
    let queued = waiting(&queue_of(&db), "STREAMFLIX WIEN 1010")[0]
        .raw
        .clone();
    let id = line_id(&db, "STREAMFLIX WIEN 1010", 10);
    assert_eq!(details_of(&db, &id).unwrap().raw, queued);

    decide_line(&db, "STREAMFLIX WIEN 1010", 10, Action::Ignore, None, false);

    assert_eq!(details_of(&db, &id).unwrap().raw, queued);
}

#[test]
fn line_details_of_an_unknown_line_are_not_found() {
    let (_dir, db) = imported(&[october()]);

    let result = details_of(&db, "no-such-line");

    assert!(matches!(result, Err(AppError::NotFound(_))), "{result:?}");
}

#[test]
fn a_line_at_the_planned_amount_is_decided_and_leaves_the_queue() {
    let (_dir, db) = imported(&[october()]);
    let id = add_subscription(&db, &subscription_form("Streamflix", "STREAMFLIX", "12.99"));

    let decision = decision_of(&db, "STREAMFLIX WIEN 1010", 10).unwrap();

    assert_eq!(
        (decision.kind, decision.subscription_id, decision.rule_id),
        (Action::Subscription, Some(id.clone()), Some(id))
    );
    assert!(waiting(&queue_of(&db), "STREAMFLIX WIEN 1010").is_empty());
}
