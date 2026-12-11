use super::import_tests::{october, open_with_accounts, open_with_accounts_and_year};
use super::line_filter::{AmountOp, DateOp, Direction, LineCondition, LineFilter};
use super::line_view::{LineStatus, LineView};
use super::lines::{AccountLines, FilterChoice, LinesSummary, account_lines};
use super::view_tests::{day, import_statement, seeded};
use crate::date::DateOrder;
use crate::db::{Change, Db, Op, Source};
use crate::documents::store::{self as documents_store, DocState, DocumentRow, LinkRow};
use crate::error::AppError;
use crate::i18n::with_lang;
use crate::review;
use crate::rules::store::Action;
use crate::rules::{RuleForm, ensure_builtins, save};
use crate::settings::{Language, NumberFormat};
use crate::test_support::statements::{StatementLine, demo_month};
use crate::test_support::subscriptions::{add as add_subscription, form as subscription_form};

const NOW: i64 = 1_700_000_000;

fn today() -> chrono::NaiveDate {
    day(2026, 11, 13)
}

fn page_of(db: &Db, account_id: Option<&str>, query: &str, filter: &LineFilter) -> AccountLines {
    account_lines(
        db,
        account_id,
        query,
        filter,
        NumberFormat::DotDecimal,
        DateOrder::DayFirst,
        today(),
    )
    .unwrap()
}

fn lines_of(db: &Db, account_id: &str) -> AccountLines {
    page_of(db, Some(account_id), "", &LineFilter::default())
}

fn lines_matching(db: &Db, account_id: &str, query: &str) -> AccountLines {
    page_of(db, Some(account_id), query, &LineFilter::default())
}

fn shown(line: &LineView) -> (&str, &str, Option<&str>, &str, bool, bool) {
    (
        line.date.as_str(),
        line.title.as_str(),
        line.original.as_deref(),
        line.amount.as_str(),
        line.credit,
        line.transfer,
    )
}

fn rule(tokens: &[&str], action: Action, item_key: Option<&str>) -> RuleForm {
    RuleForm {
        contains: tokens.iter().map(|t| (*t).to_string()).collect(),
        amount: None,
        tolerance: None,
        account_id: None,
        own_counterparty: false,
        action,
        item_key: item_key.map(Into::into),
    }
}

fn line_titled<'a>(page: &'a AccountLines, title: &str) -> &'a LineView {
    page.groups
        .iter()
        .flat_map(|g| &g.lines)
        .find(|l| l.title == title)
        .unwrap_or_else(|| panic!("no line {title}"))
}

fn status_of(page: &AccountLines, title: &str) -> (LineStatus, Option<String>) {
    let line = line_titled(page, title);
    (line.status, line.note.clone())
}

/// October imported with an own-account transfer, two rules and the built-in rules.
fn decided_october() -> (tempfile::TempDir, Db) {
    let (dir, db) = open_with_accounts_and_year();
    ensure_builtins(&db, NOW, Source::App).unwrap();
    save(
        &db,
        None,
        &rule(&["Nordwind"], Action::Ignore, None),
        NOW,
        Source::Ui,
    )
    .unwrap();
    save(
        &db,
        None,
        &rule(&["Seitenweise"], Action::Anv, Some("books")),
        NOW,
        Source::Ui,
    )
    .unwrap();
    let mut statement = october();
    statement.lines.insert(
        1,
        StatementLine {
            text: "Dauerauftrag".into(),
            extra: vec![
                "HOUSEHOLD".into(),
                "AT94 1999 9000 0000 0002".into(),
                "HAUSHALT".into(),
            ],
            value_date: day(2026, 10, 2),
            cents: -50_000,
        },
    );
    import_statement(&db, dir.path(), &statement);
    (dir, db)
}

fn decide_by_hand(db: &Db, title: &str, action: Action) {
    let id = line_titled(&lines_of(db, "account-1"), title).id.clone();
    review::decide(db, &id, action, None, None, false, NOW, Source::Ui).unwrap();
}

#[test]
fn the_account_page_groups_lines_by_statement_newest_first() {
    let (_dir, db) = seeded();

    let page = lines_of(&db, "demo-account-1");

    assert_eq!(page.id.as_deref(), Some("demo-account-1"));
    assert_eq!(page.name, "Private");
    assert_eq!(page.iban_masked, "AT•• •••• 0001");
    let heads: Vec<(&str, &str, &str)> = page
        .groups
        .iter()
        .map(|g| (g.label.as_str(), g.range.as_str(), g.count.as_str()))
        .collect();
    assert_eq!(heads.len(), 11);
    assert_eq!(heads[0], ("Nr. 011/2026", "1 Nov – 10 Nov", "6 lines"));
    assert_eq!(heads[1], ("Nr. 010/2026", "1 Oct – 21 Oct", "8 lines"));
    assert_eq!(heads[10], ("Nr. 001/2026", "1 Jan – 21 Jan", "8 lines"));
}

#[test]
fn a_household_without_february_has_no_group_for_it() {
    let (_dir, db) = seeded();

    let page = lines_of(&db, "demo-account-2");

    let labels: Vec<&str> = page.groups.iter().map(|g| g.label.as_str()).collect();
    assert_eq!(labels.len(), 10);
    assert!(!labels.contains(&"Nr. 002/2026"));
    assert_eq!(labels[0], "Nr. 011/2026");
    assert_eq!(labels[9], "Nr. 001/2026");
}

#[test]
fn a_group_whose_older_statement_is_not_its_predecessor_says_what_was_never_imported() {
    let (_dir, db) = seeded();

    let household = lines_of(&db, "demo-account-2");
    let private = lines_of(&db, "demo-account-1");

    let missing: Vec<(&str, Option<&str>)> = household
        .groups
        .iter()
        .filter(|g| g.missing_before.is_some())
        .map(|g| (g.label.as_str(), g.missing_before.as_deref()))
        .collect();
    assert_eq!(
        missing,
        [("Nr. 003/2026", Some("Nr. 002/2026 was never imported"))]
    );
    assert!(private.groups.iter().all(|g| g.missing_before.is_none()));
}

#[test]
fn several_missing_statements_are_named_by_the_two_that_surround_them() {
    for (older, newer, expected) in [
        (
            demo_month(1, 2026, 1, 141_230),
            demo_month(4, 2026, 4, 141_230),
            "Statements between Nr. 001/2026 and Nr. 004/2026 were never imported",
        ),
        (
            demo_month(12, 2025, 12, 141_230),
            demo_month(2, 2026, 2, 141_230),
            "Statements between Nr. 012/2025 and Nr. 002/2026 were never imported",
        ),
    ] {
        let (dir, db) = open_with_accounts();
        import_statement(&db, dir.path(), &older);
        import_statement(&db, dir.path(), &newer);

        let page = lines_of(&db, "account-1");

        assert_eq!(page.groups[0].missing_before.as_deref(), Some(expected));
        assert_eq!(page.groups[1].missing_before, None, "{expected}");
    }
}

#[test]
fn consecutive_statements_across_a_year_boundary_miss_nothing() {
    let (dir, db) = open_with_accounts();
    let december = demo_month(12, 2025, 12, 141_230);
    import_statement(&db, dir.path(), &december);
    import_statement(
        &db,
        dir.path(),
        &demo_month(1, 2026, 1, december.new_balance()),
    );

    let page = lines_of(&db, "account-1");

    assert_eq!(page.groups[0].missing_before, None);
}

#[test]
fn a_statement_entirely_before_the_first_tax_year_is_left_out() {
    let (dir, db) = open_with_accounts_and_year();
    let december = demo_month(12, 2025, 12, 141_230);
    import_statement(&db, dir.path(), &december);
    import_statement(
        &db,
        dir.path(),
        &demo_month(1, 2026, 1, december.new_balance()),
    );

    let page = lines_of(&db, "account-1");

    let labels: Vec<&str> = page.groups.iter().map(|g| g.label.as_str()).collect();
    assert_eq!(labels, ["Nr. 001/2026"]);
    let months: Vec<&str> = page.months.iter().map(|m| m.value.as_str()).collect();
    assert_eq!(months, ["2026-01"]);
}

#[test]
fn a_statement_spanning_the_first_tax_year_shows_only_its_lines_and_months_from_that_year_on() {
    let (dir, db) = open_with_accounts_and_year();
    import_statement(&db, dir.path(), &super::import_tests::two_year_statement());

    let page = lines_of(&db, "account-1");

    assert_eq!(page.groups.len(), 1);
    assert_eq!(page.groups[0].count, "7 lines");
    assert_eq!(page.groups[0].lines.len(), 7);
    assert_eq!(
        page.groups[0]
            .lines
            .iter()
            .filter(|l| l.title == "STREAMFLIX WIEN 1010")
            .count(),
        1
    );
    let months: Vec<&str> = page.months.iter().map(|m| m.value.as_str()).collect();
    assert_eq!(months, ["2026-01"]);
}

#[test]
fn the_list_of_all_accounts_also_leaves_out_lines_before_the_first_tax_year() {
    let (dir, db) = open_with_accounts_and_year();
    import_statement(&db, dir.path(), &super::import_tests::two_year_statement());

    let page = page_of(&db, None, "", &LineFilter::default());

    assert_eq!(page.groups.len(), 1);
    assert_eq!(page.groups[0].lines.len(), 7);
}

#[test]
fn every_statement_and_line_shows_when_no_tax_year_exists() {
    let (dir, db) = open_with_accounts();
    import_statement(&db, dir.path(), &super::import_tests::two_year_statement());

    let page = lines_of(&db, "account-1");

    assert_eq!(page.groups[0].lines.len(), 8);
    let months: Vec<&str> = page.months.iter().map(|m| m.value.as_str()).collect();
    assert_eq!(months, ["2026-01", "2025-12"]);
}

#[test]
fn lines_show_their_day_title_foreign_amount_signed_amount_and_flags() {
    let (_dir, db) = seeded();

    let page = lines_of(&db, "demo-account-1");

    let lines: Vec<_> = page.groups[1].lines.iter().map(shown).collect();
    assert_eq!(
        lines,
        [
            (
                "21 Oct",
                "CAFE LINDE DORNBIRN 6850",
                None,
                "−€6.21",
                false,
                false
            ),
            (
                "14 Oct",
                "BUCHHANDLUNG SEITENWEISE",
                None,
                "−€46.90",
                false,
                false
            ),
            (
                "10 Oct",
                "LUMEN AI SAN FRANCISCO",
                Some("USD 24.00"),
                "−€22.48",
                false,
                false
            ),
            (
                "7 Oct",
                "STREAMFLIX WIEN 1010",
                None,
                "−€12.99",
                false,
                false
            ),
            (
                "5 Oct",
                "TANKSTELLE RHEIN LUSTENAU 6890",
                None,
                "−€58.30",
                false,
                false
            ),
            (
                "3 Oct",
                "HAUSVERWALTUNG MUSTER",
                None,
                "−€980.00",
                false,
                false
            ),
            ("2 Oct", "HOUSEHOLD", None, "−€500.00", false, true),
            (
                "1 Oct",
                "NORDWIND SOFTWARE GMBH",
                None,
                "+€2,850.00",
                true,
                false
            ),
        ]
    );
}

#[test]
fn lines_are_listed_newest_first_by_value_date_whatever_their_bank_order() {
    let (dir, db) = open_with_accounts();
    let mut statement = october();
    let line = |text: &str, d, cents| StatementLine {
        text: text.into(),
        extra: vec![],
        value_date: day(2026, 10, d),
        cents,
    };
    statement.lines = vec![
        line("Entgelt A", 12, -100),
        line("Entgelt B", 5, -200),
        line("Entgelt C", 20, -300),
    ];
    import_statement(&db, dir.path(), &statement);

    let page = lines_of(&db, "account-1");

    assert_eq!(titles(&page), ["Entgelt C", "Entgelt A", "Entgelt B"]);
}

#[test]
fn lines_of_the_same_day_are_listed_in_reverse_bank_order() {
    let (dir, db) = open_with_accounts();
    let mut statement = october();
    let line = |text: &str, d, cents| StatementLine {
        text: text.into(),
        extra: vec![],
        value_date: day(2026, 10, d),
        cents,
    };
    statement.lines = vec![
        line("Entgelt A", 3, -100),
        line("Entgelt B", 5, -200),
        line("Entgelt C", 5, -300),
        line("Entgelt D", 5, -400),
        line("Entgelt E", 7, -500),
    ];
    import_statement(&db, dir.path(), &statement);

    let page = lines_of(&db, "account-1");

    assert_eq!(
        titles(&page),
        [
            "Entgelt E",
            "Entgelt D",
            "Entgelt C",
            "Entgelt B",
            "Entgelt A"
        ]
    );
}

#[test]
fn amounts_and_days_follow_the_number_format_and_date_order() {
    let (_dir, db) = seeded();

    let page = account_lines(
        &db,
        Some("demo-account-1"),
        "",
        &LineFilter::default(),
        NumberFormat::CommaDecimal,
        DateOrder::MonthFirst,
        today(),
    )
    .unwrap();

    let first = &page.groups[1].lines[7];
    assert_eq!(
        (first.date.as_str(), first.amount.as_str()),
        ("Oct 1", "+€2.850,00")
    );
    assert_eq!(page.groups[1].range, "Oct 1 – Oct 21");
    let foreign = &page.groups[1].lines[2];
    assert_eq!(foreign.original.as_deref(), Some("USD 24,00"));
}

#[test]
fn a_line_without_merchant_or_counterparty_shows_its_booking_text_and_a_single_line_is_singular() {
    let (dir, db) = open_with_accounts();
    let mut statement = october();
    statement.lines = vec![StatementLine {
        text: "Entgelt".into(),
        extra: vec![],
        value_date: day(2026, 10, 28),
        cents: -250,
    }];
    import_statement(&db, dir.path(), &statement);

    let page = lines_of(&db, "account-1");

    assert_eq!(page.groups.len(), 1);
    assert_eq!(page.groups[0].count, "1 line");
    assert_eq!(
        shown(&page.groups[0].lines[0]),
        ("28 Oct", "Entgelt", None, "−€2.50", false, false)
    );
}

#[test]
fn a_query_keeps_only_the_lines_containing_it_ignoring_case() {
    let (_dir, db) = decided_october();

    let page = lines_matching(&db, "account-1", "  seitenWEISE ");

    assert_eq!(page.groups.len(), 1);
    assert_eq!(page.groups[0].count, "1 line");
    let titles: Vec<&str> = page.groups[0]
        .lines
        .iter()
        .map(|l| l.title.as_str())
        .collect();
    assert_eq!(titles, ["BUCHHANDLUNG SEITENWEISE"]);
}

#[test]
fn a_query_ignores_accents_in_the_line_text() {
    let (dir, db) = open_with_accounts();
    let mut statement = october();
    statement.lines = vec![
        StatementLine {
            text: "Entgelt Café Zürich".into(),
            extra: vec![],
            value_date: day(2026, 10, 28),
            cents: -250,
        },
        StatementLine {
            text: "Entgelt Kontoführung".into(),
            extra: vec![],
            value_date: day(2026, 10, 29),
            cents: -300,
        },
    ];
    import_statement(&db, dir.path(), &statement);

    for query in ["cafe zurich", "CAFÉ", "kontofuhrung"] {
        let page = lines_matching(&db, "account-1", query);

        assert_eq!(page.groups.len(), 1, "{query}");
        assert_eq!(page.groups[0].lines.len(), 1, "{query}");
    }
    let page = lines_matching(&db, "account-1", "CAFE ZURICH");
    assert_eq!(page.groups[0].lines[0].title, "Entgelt Café Zürich");
}

#[test]
fn a_line_says_what_it_was_decided_as_and_an_undecided_one_reads_ignore() {
    let (_dir, db) = decided_october();
    let subscription_id = add_subscription(
        &db,
        &subscription_form("Streamflix", "NO SUCH TEXT", "12.99"),
    );
    let line_id = line_titled(&lines_of(&db, "account-1"), "STREAMFLIX WIEN 1010")
        .id
        .clone();
    review::decide(
        &db,
        &line_id,
        Action::Subscription,
        None,
        Some(subscription_id),
        false,
        NOW,
        Source::Ui,
    )
    .unwrap();

    let page = lines_of(&db, "account-1");

    for (title, action) in [
        ("BUCHHANDLUNG SEITENWEISE", Action::Anv),
        ("STREAMFLIX WIEN 1010", Action::Subscription),
        ("NORDWIND SOFTWARE GMBH", Action::Ignore),
        ("LUMEN AI SAN FRANCISCO", Action::Ignore),
    ] {
        assert_eq!(line_titled(&page, title).action, action, "{title}");
    }
    assert_eq!(
        serde_json::to_value(line_titled(&page, "BUCHHANDLUNG SEITENWEISE")).unwrap()["action"],
        "anv"
    );
}

#[test]
fn a_query_matches_the_booking_text_of_a_line_shown_under_its_counterparty() {
    let (_dir, db) = decided_october();

    let page = lines_matching(&db, "account-1", "dauerauftrag");

    let titles: Vec<&str> = page
        .groups
        .iter()
        .flat_map(|g| &g.lines)
        .map(|l| l.title.as_str())
        .collect();
    assert_eq!(titles, ["HOUSEHOLD"]);
}

#[test]
fn statements_without_a_matching_line_are_left_out_while_a_query_is_set() {
    let (_dir, db) = decided_october();

    let page = lines_matching(&db, "account-1", "no such merchant");

    assert!(page.groups.is_empty());
    assert_eq!(lines_of(&db, "account-1").groups.len(), 1);
}

#[test]
fn an_account_without_statements_has_no_groups() {
    let (_dir, db) = open_with_accounts();

    let page = lines_of(&db, "account-3");

    assert_eq!(page.name, "Business");
    assert!(page.groups.is_empty());
}

#[test]
fn lines_of_an_unknown_account_are_not_found() {
    let (_dir, db) = open_with_accounts();

    let err = account_lines(
        &db,
        Some("no-such-account"),
        "",
        &LineFilter::default(),
        NumberFormat::DotDecimal,
        DateOrder::DayFirst,
        today(),
    )
    .unwrap_err();

    assert!(matches!(err, AppError::NotFound(_)), "{err:?}");
}

#[test]
fn a_line_without_a_decision_waits_for_review() {
    let (_dir, db) = decided_october();

    let page = lines_of(&db, "account-1");

    assert_eq!(
        status_of(&page, "LUMEN AI SAN FRANCISCO"),
        (LineStatus::Review, Some("Waiting for review".into()))
    );
}

#[test]
fn an_item_decision_shows_the_label_of_its_item() {
    let (_dir, db) = decided_october();

    let page = lines_of(&db, "account-1");

    assert_eq!(
        status_of(&page, "BUCHHANDLUNG SEITENWEISE"),
        (LineStatus::Anv, Some("Books".into()))
    );
}

#[test]
fn an_ignored_transfer_between_own_accounts_is_a_transfer_without_a_note() {
    let (_dir, db) = decided_october();

    let page = lines_of(&db, "account-1");

    assert_eq!(status_of(&page, "HOUSEHOLD"), (LineStatus::Transfer, None));
}

#[test]
fn a_line_the_built_in_transfer_rule_ignored_shows_as_a_transfer_whatever_its_stored_flag() {
    let (dir, db) = open_with_accounts_and_year();
    ensure_builtins(&db, NOW, Source::App).unwrap();
    let mut statement = october();
    statement.lines.insert(
        1,
        StatementLine {
            text: "Dauerauftrag".into(),
            extra: vec!["HOUSEHOLD".into(), "HAUSHALT".into()],
            value_date: day(2026, 10, 2),
            cents: -50_000,
        },
    );
    import_statement(&db, dir.path(), &statement);
    assert_eq!(
        status_of(&lines_of(&db, "account-1"), "HOUSEHOLD").0,
        LineStatus::Review
    );

    crate::accounts::edit(
        &db,
        "account-2",
        crate::accounts::AccountEdit {
            name: "Household".into(),
            bank: "Example Sparkasse".into(),
            own: true,
            statement_name: Some("HOUSEHOLD".into()),
            opened_on: None,
            closed_on: None,
        },
    )
    .unwrap();

    assert_eq!(
        status_of(&lines_of(&db, "account-1"), "HOUSEHOLD"),
        (LineStatus::Transfer, None)
    );
}

#[test]
fn an_ignore_by_rule_says_so_and_an_ignore_by_hand_does_not() {
    let (_dir, db) = decided_october();
    decide_by_hand(&db, "STREAMFLIX WIEN 1010", Action::Ignore);

    let page = lines_of(&db, "account-1");

    assert_eq!(
        status_of(&page, "NORDWIND SOFTWARE GMBH"),
        (LineStatus::Ignored, Some("Ignored by rule".into()))
    );
    assert_eq!(
        status_of(&page, "STREAMFLIX WIEN 1010"),
        (LineStatus::Ignored, Some("Ignored".into()))
    );
}

#[test]
fn a_subscription_decision_is_a_subscription_without_a_note() {
    let (_dir, db) = decided_october();
    let subscription_id = add_subscription(
        &db,
        &subscription_form("Streamflix", "NO SUCH TEXT", "12.99"),
    );
    let line_id = line_titled(&lines_of(&db, "account-1"), "STREAMFLIX WIEN 1010")
        .id
        .clone();
    review::decide(
        &db,
        &line_id,
        Action::Subscription,
        None,
        Some(subscription_id),
        false,
        NOW,
        Source::Ui,
    )
    .unwrap();

    let page = lines_of(&db, "account-1");

    assert_eq!(
        status_of(&page, "STREAMFLIX WIEN 1010"),
        (LineStatus::Subscription, None)
    );
}

#[test]
fn a_line_carries_the_item_or_subscription_it_was_decided_as() {
    let (_dir, db) = decided_october();
    let subscription_id = add_subscription(
        &db,
        &subscription_form("Streamflix", "NO SUCH TEXT", "12.99"),
    );
    let line_id = line_titled(&lines_of(&db, "account-1"), "STREAMFLIX WIEN 1010")
        .id
        .clone();
    review::decide(
        &db,
        &line_id,
        Action::Subscription,
        None,
        Some(subscription_id.clone()),
        false,
        NOW,
        Source::Ui,
    )
    .unwrap();

    let page = lines_of(&db, "account-1");

    let carried = |title: &str| {
        let line = line_titled(&page, title);
        (line.item_key.clone(), line.subscription_id.clone())
    };
    assert_eq!(
        carried("BUCHHANDLUNG SEITENWEISE"),
        (Some("books".into()), None)
    );
    assert_eq!(
        carried("STREAMFLIX WIEN 1010"),
        (None, Some(subscription_id))
    );
    assert_eq!(carried("NORDWIND SOFTWARE GMBH"), (None, None));
    assert_eq!(carried("LUMEN AI SAN FRANCISCO"), (None, None));
}

#[test]
fn a_line_serializes_its_item_and_subscription_in_camel_case() {
    let (_dir, db) = decided_october();
    let page = lines_of(&db, "account-1");

    let value = serde_json::to_value(line_titled(&page, "BUCHHANDLUNG SEITENWEISE")).unwrap();

    assert_eq!(value["itemKey"], "books");
    assert_eq!(value["subscriptionId"], serde_json::Value::Null);
}

fn only(condition: LineCondition) -> LineFilter {
    LineFilter {
        open: false,
        conditions: vec![condition],
    }
}

fn open_only() -> LineFilter {
    LineFilter {
        open: true,
        conditions: vec![],
    }
}

/// Streamflix, counting as `item_key` when given, decided on the Streamflix line; returns its id.
fn streamflix_decided(db: &Db, item_key: Option<&str>) -> String {
    let mut form = subscription_form("Streamflix", "NO SUCH TEXT", "12.99");
    form.item_key = item_key.map(Into::into);
    let subscription_id = add_subscription(db, &form);
    let line_id = line_titled(&lines_of(db, "account-1"), "STREAMFLIX WIEN 1010")
        .id
        .clone();
    review::decide(
        db,
        &line_id,
        Action::Subscription,
        None,
        Some(subscription_id.clone()),
        false,
        NOW,
        Source::Ui,
    )
    .unwrap();
    subscription_id
}

fn amount(op: AmountOp, value: &str) -> LineCondition {
    LineCondition::Amount {
        op,
        value: value.into(),
    }
}

fn date_is(op: DateOp, value: &str) -> LineCondition {
    LineCondition::Date {
        op,
        value: value.into(),
    }
}

fn titles(page: &AccountLines) -> Vec<&str> {
    page.groups
        .iter()
        .flat_map(|g| &g.lines)
        .map(|l| l.title.as_str())
        .collect()
}

fn titles_with(db: &Db, filter: &LineFilter) -> Vec<String> {
    let page = page_of(db, Some("account-1"), "", filter);
    titles(&page).into_iter().map(String::from).collect()
}

/// Private: September and November; Household: October.
fn two_accounts() -> (tempfile::TempDir, Db) {
    let (dir, db) = open_with_accounts();
    let mut household = demo_month(3, 2026, 10, 141_230);
    household.iban = "AT94 1999 9000 0000 0002".into();
    for statement in [
        demo_month(9, 2026, 9, 141_230),
        household,
        demo_month(11, 2026, 11, 141_230),
    ] {
        import_statement(&db, dir.path(), &statement);
    }
    (dir, db)
}

#[test]
fn all_accounts_interleave_their_statements_by_end_date_newest_first() {
    let (_dir, db) = two_accounts();

    let page = page_of(&db, None, "", &LineFilter::default());

    assert_eq!(page.id, None);
    assert_eq!(page.name, "All transactions");
    assert_eq!(page.iban_masked, "");
    let labels: Vec<&str> = page.groups.iter().map(|g| g.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Private · Nr. 011/2026",
            "Household · Nr. 003/2026",
            "Private · Nr. 009/2026"
        ]
    );
}

#[test]
fn the_list_of_all_accounts_is_named_in_german_for_a_german_ui() {
    let (_dir, db) = two_accounts();

    let page = with_lang(Language::De, || {
        page_of(&db, None, "", &LineFilter::default())
    });

    assert_eq!(page.name, "Alle Buchungen");
}

#[test]
fn an_account_page_keeps_its_own_id_and_unprefixed_labels() {
    let (_dir, db) = two_accounts();

    let page = lines_of(&db, "account-1");

    assert_eq!(page.id.as_deref(), Some("account-1"));
    let labels: Vec<&str> = page.groups.iter().map(|g| g.label.as_str()).collect();
    assert_eq!(labels, ["Nr. 011/2026", "Nr. 009/2026"]);
}

#[test]
fn months_list_each_month_with_lines_newest_first() {
    let (_dir, db) = two_accounts();

    let page = page_of(&db, None, "", &LineFilter::default());

    let months: Vec<(&str, &str)> = page
        .months
        .iter()
        .map(|m| (m.value.as_str(), m.label.as_str()))
        .collect();
    assert_eq!(
        months,
        [
            ("2026-11", "November 2026"),
            ("2026-10", "October 2026"),
            ("2026-09", "September 2026")
        ]
    );
    let account = lines_of(&db, "account-1");
    assert_eq!(account.months.len(), 2);
}

#[test]
fn months_are_labelled_in_german_for_a_german_ui() {
    let (_dir, db) = two_accounts();

    let page = with_lang(Language::De, || {
        page_of(&db, None, "", &LineFilter::default())
    });

    assert_eq!(page.months[1].label, "Oktober 2026");
}

#[test]
fn not_ignored_drops_ignored_lines_and_transfers_but_keeps_the_rest() {
    let (_dir, db) = decided_october();
    streamflix_decided(&db, None);

    let page = page_of(&db, Some("account-1"), "", &only(LineCondition::NotIgnored));

    assert_eq!(
        titles(&page),
        [
            "CAFE LINDE DORNBIRN 6850",
            "BUCHHANDLUNG SEITENWEISE",
            "LUMEN AI SAN FRANCISCO",
            "STREAMFLIX WIEN 1010",
            "TANKSTELLE RHEIN LUSTENAU 6890",
            "HAUSVERWALTUNG MUSTER",
        ]
    );
}

#[test]
fn showing_open_lines_keeps_only_those_waiting_for_review() {
    let (_dir, db) = decided_october();

    let page = page_of(&db, Some("account-1"), "", &open_only());

    assert_eq!(
        titles(&page),
        [
            "CAFE LINDE DORNBIRN 6850",
            "LUMEN AI SAN FRANCISCO",
            "STREAMFLIX WIEN 1010",
            "TANKSTELLE RHEIN LUSTENAU 6890",
            "HAUSVERWALTUNG MUSTER",
        ]
    );
    assert_eq!(page.groups[0].count, "5 lines");
}

#[test]
fn a_statement_left_without_lines_is_omitted_when_narrowing_and_kept_when_not() {
    let (dir, db) = open_with_accounts();
    import_statement(&db, dir.path(), &demo_month(9, 2026, 9, 141_230));
    import_statement(&db, dir.path(), &october());

    let unnarrowed = lines_of(&db, "account-1");
    let narrowed = page_of(
        &db,
        Some("account-1"),
        "",
        &only(date_is(DateOp::InMonth, "2026-10")),
    );

    let labels = |page: &AccountLines| -> Vec<String> {
        page.groups.iter().map(|g| g.label.clone()).collect()
    };
    assert_eq!(labels(&unnarrowed), ["Nr. 010/2026", "Nr. 009/2026"]);
    assert_eq!(labels(&narrowed), ["Nr. 010/2026"]);
}

#[test]
fn the_summary_is_absent_while_nothing_narrows_the_lines() {
    let (_dir, db) = decided_october();

    assert_eq!(lines_of(&db, "account-1").summary, None);
    assert_eq!(lines_matching(&db, "account-1", "   ").summary, None);
    assert_eq!(
        page_of(
            &db,
            Some("account-1"),
            "",
            &LineFilter {
                open: false,
                conditions: vec![]
            }
        )
        .summary,
        None
    );
}

#[test]
fn a_query_sums_the_lines_it_lists() {
    let (_dir, db) = decided_october();

    let page = lines_matching(&db, "account-1", "seitenweise");
    let credit = lines_matching(&db, "account-1", "nordwind");

    assert_eq!(
        page.summary,
        Some(LinesSummary {
            count: "1 line".into(),
            credits: None,
            debits: Some("−€46.90".into()),
            total: "−€46.90".into(),
        })
    );
    assert_eq!(
        credit.summary,
        Some(LinesSummary {
            count: "1 line".into(),
            credits: Some("+€2,850.00".into()),
            debits: None,
            total: "+€2,850.00".into(),
        })
    );
}

#[test]
fn the_open_toggle_sums_the_lines_it_lists() {
    let (_dir, db) = decided_october();

    let page = page_of(&db, Some("account-1"), "", &open_only());

    assert_eq!(
        page.summary,
        Some(LinesSummary {
            count: "5 lines".into(),
            credits: None,
            debits: Some("−€1,079.98".into()),
            total: "−€1,079.98".into(),
        })
    );
}

#[test]
fn a_condition_sums_credits_and_debits_apart_and_nets_them() {
    let (_dir, db) = decided_october();

    let page = page_of(
        &db,
        Some("account-1"),
        "",
        &only(date_is(DateOp::Before, "2026-10-03")),
    );

    assert_eq!(
        page.summary,
        Some(LinesSummary {
            count: "2 lines".into(),
            credits: Some("+€2,850.00".into()),
            debits: Some("−€500.00".into()),
            total: "+€2,350.00".into(),
        })
    );
}

#[test]
fn the_summary_counts_in_german_for_a_german_ui() {
    let (_dir, db) = decided_october();

    let (one, two) = with_lang(Language::De, || {
        (
            lines_matching(&db, "account-1", "seitenweise"),
            page_of(
                &db,
                Some("account-1"),
                "",
                &only(date_is(DateOp::Before, "2026-10-03")),
            ),
        )
    });

    assert_eq!(one.summary.unwrap().count, "1 Buchung");
    assert_eq!(two.summary.unwrap().count, "2 Buchungen");
}

#[test]
fn a_description_condition_is_no_longer_accepted() {
    let result: Result<LineFilter, _> = serde_json::from_str(
        r#"{"open":false,"conditions":[{"field":"description","text":"linde"}]}"#,
    );

    assert!(result.is_err());
}

#[test]
fn amount_conditions_compare_without_sign() {
    let (dir, db) = open_with_accounts();
    let mut statement = october();
    let line = |text: &str, cents| StatementLine {
        text: text.into(),
        extra: vec![],
        value_date: day(2026, 10, 5),
        cents,
    };
    statement.lines = vec![
        line("Gebuehr", -1_200),
        line("Gutschrift", 1_200),
        line("Kleinbetrag", -500),
    ];
    import_statement(&db, dir.path(), &statement);

    for (op, value, expected) in [
        (AmountOp::Above, "10", vec!["Gutschrift", "Gebuehr"]),
        (AmountOp::Below, "10", vec!["Kleinbetrag"]),
        (AmountOp::Equals, "12", vec!["Gutschrift", "Gebuehr"]),
        (AmountOp::Equals, "5,00", vec!["Kleinbetrag"]),
        (AmountOp::Above, "12", vec![]),
        (AmountOp::Below, "-10", vec!["Kleinbetrag"]),
    ] {
        let filter = only(amount(op, value));

        assert_eq!(titles_with(&db, &filter), expected, "{op:?} {value}");
    }
}

#[test]
fn two_amount_conditions_form_a_range() {
    let (_dir, db) = decided_october();
    let filter = LineFilter {
        open: false,
        conditions: vec![amount(AmountOp::Above, "10"), amount(AmountOp::Below, "50")],
    };

    assert_eq!(
        titles_with(&db, &filter),
        [
            "BUCHHANDLUNG SEITENWEISE",
            "LUMEN AI SAN FRANCISCO",
            "STREAMFLIX WIEN 1010"
        ]
    );
}

#[test]
fn an_amount_that_is_empty_or_unreadable_keeps_every_line() {
    let (_dir, db) = decided_october();

    for value in ["", "  ", "abc", "12 euro"] {
        let filter = only(amount(AmountOp::Above, value));

        assert_eq!(titles_with(&db, &filter).len(), 8, "{value:?}");
    }
}

#[test]
fn date_conditions_compare_the_value_date_of_a_line() {
    let (_dir, db) = decided_october();

    for (op, value, expected) in [
        (DateOp::On, "2026-10-14", vec!["BUCHHANDLUNG SEITENWEISE"]),
        (
            DateOp::Before,
            "2026-10-03",
            vec!["HOUSEHOLD", "NORDWIND SOFTWARE GMBH"],
        ),
        (
            DateOp::After,
            "2026-10-14",
            vec!["CAFE LINDE DORNBIRN 6850"],
        ),
        (DateOp::On, "2026-10-15", vec![]),
    ] {
        let filter = only(date_is(op, value));

        assert_eq!(titles_with(&db, &filter), expected, "{op:?} {value}");
    }
}

#[test]
fn last_days_count_back_from_today_including_today() {
    let (_dir, db) = decided_october();
    let page_on = |today: chrono::NaiveDate, days: &str| {
        let page = account_lines(
            &db,
            Some("account-1"),
            "",
            &only(date_is(DateOp::LastDays, days)),
            NumberFormat::DotDecimal,
            DateOrder::DayFirst,
            today,
        )
        .unwrap();
        titles(&page).len()
    };

    assert_eq!(page_on(day(2026, 10, 30), "30"), 8, "day today-29 is in");
    assert_eq!(page_on(day(2026, 10, 31), "30"), 7, "day today-30 is out");
    assert_eq!(page_on(day(2026, 10, 21), "1"), 1, "today only");
    assert_eq!(page_on(day(2026, 10, 10), "30"), 6, "later days are out");
}

#[test]
fn in_month_keeps_the_lines_of_that_month() {
    let (_dir, db) = two_accounts();

    for (month, expected) in [
        ("2026-10", vec!["Household · Nr. 003/2026"]),
        ("2026-11", vec!["Private · Nr. 011/2026"]),
        ("2026-08", vec![]),
    ] {
        let page = page_of(&db, None, "", &only(date_is(DateOp::InMonth, month)));

        let labels: Vec<&str> = page.groups.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(labels, expected, "{month}");
    }
}

#[test]
fn a_date_that_is_empty_or_unreadable_keeps_every_line() {
    let (_dir, db) = decided_october();

    for (op, value) in [
        (DateOp::On, ""),
        (DateOp::Before, "soon"),
        (DateOp::After, "2026-13-45"),
        (DateOp::LastDays, ""),
        (DateOp::LastDays, "abc"),
        (DateOp::LastDays, "0"),
        (DateOp::InMonth, "  "),
    ] {
        let filter = only(date_is(op, value));

        assert_eq!(titles_with(&db, &filter).len(), 8, "{op:?} {value:?}");
    }
}

#[test]
fn an_account_condition_keeps_only_the_listed_accounts() {
    let (_dir, db) = two_accounts();

    let page = page_of(
        &db,
        None,
        "",
        &only(LineCondition::Account {
            ids: vec!["account-2".into()],
        }),
    );

    let labels: Vec<&str> = page.groups.iter().map(|g| g.label.as_str()).collect();
    assert_eq!(labels, ["Household · Nr. 003/2026"]);
    let both = page_of(
        &db,
        None,
        "",
        &only(LineCondition::Account {
            ids: vec!["account-1".into(), "account-2".into()],
        }),
    );
    assert_eq!(both.groups.len(), 3);
}

#[test]
fn an_account_condition_without_ids_keeps_every_account() {
    let (_dir, db) = two_accounts();

    let page = page_of(&db, None, "", &only(LineCondition::Account { ids: vec![] }));

    assert_eq!(page.groups.len(), 3);
}

#[test]
fn the_frontend_sends_a_filter_as_camel_case_with_the_condition_field_as_tag() {
    let filter: LineFilter = serde_json::from_str(
        r#"{"open":true,"conditions":[
            {"field":"amount","op":"above","value":"10"},
            {"field":"date","op":"lastDays","value":"30"},
            {"field":"account","ids":["account-1"]},
            {"field":"direction","value":"incoming"},
            {"field":"anvItem","value":"literature"},
            {"field":"subscription","value":"sub-1"},
            {"field":"noReceipt"},
            {"field":"notIgnored"}]}"#,
    )
    .unwrap();

    assert_eq!(
        filter,
        LineFilter {
            open: true,
            conditions: vec![
                amount(AmountOp::Above, "10"),
                date_is(DateOp::LastDays, "30"),
                LineCondition::Account {
                    ids: vec!["account-1".into()]
                },
                LineCondition::Direction {
                    value: Direction::Incoming
                },
                anv_item("literature"),
                subscription("sub-1"),
                LineCondition::NoReceipt,
                LineCondition::NotIgnored,
            ],
        }
    );
}

#[test]
fn an_empty_filter_with_the_open_toggle_serializes_as_the_frontend_sends_it() {
    assert_eq!(
        serde_json::to_value(open_only()).unwrap(),
        serde_json::json!({"open": true, "conditions": []})
    );
    assert_eq!(
        serde_json::to_value(LineCondition::Direction {
            value: Direction::Outgoing
        })
        .unwrap(),
        serde_json::json!({"field": "direction", "value": "outgoing"})
    );
    assert_eq!(
        serde_json::to_value(anv_item("books")).unwrap(),
        serde_json::json!({"field": "anvItem", "value": "books"})
    );
    assert_eq!(
        serde_json::to_value(subscription("sub-1")).unwrap(),
        serde_json::json!({"field": "subscription", "value": "sub-1"})
    );
}

fn anv_item(value: &str) -> LineCondition {
    LineCondition::AnvItem {
        value: value.into(),
    }
}

fn subscription(value: &str) -> LineCondition {
    LineCondition::Subscription {
        value: value.into(),
    }
}

#[test]
fn direction_keeps_credits_or_debits() {
    let (_dir, db) = decided_october();

    let incoming = titles_with(
        &db,
        &only(LineCondition::Direction {
            value: Direction::Incoming,
        }),
    );
    let outgoing = titles_with(
        &db,
        &only(LineCondition::Direction {
            value: Direction::Outgoing,
        }),
    );

    assert_eq!(incoming, ["NORDWIND SOFTWARE GMBH"]);
    assert_eq!(
        outgoing,
        [
            "CAFE LINDE DORNBIRN 6850",
            "BUCHHANDLUNG SEITENWEISE",
            "LUMEN AI SAN FRANCISCO",
            "STREAMFLIX WIEN 1010",
            "TANKSTELLE RHEIN LUSTENAU 6890",
            "HAUSVERWALTUNG MUSTER",
            "HOUSEHOLD",
        ]
    );
}

#[test]
fn an_anv_item_condition_keeps_the_lines_decided_as_that_item() {
    let (_dir, db) = decided_october();

    assert_eq!(
        titles_with(&db, &only(anv_item("books"))),
        ["BUCHHANDLUNG SEITENWEISE"]
    );
    assert_eq!(
        titles_with(&db, &only(anv_item("no-such-item"))),
        Vec::<String>::new()
    );
}

#[test]
fn an_anv_item_condition_also_keeps_lines_of_a_subscription_that_counts_as_it() {
    let (_dir, db) = decided_october();
    streamflix_decided(&db, Some("books"));

    let kept = titles_with(&db, &only(anv_item("books")));

    assert_eq!(kept, ["BUCHHANDLUNG SEITENWEISE", "STREAMFLIX WIEN 1010"]);
}

#[test]
fn a_subscription_condition_keeps_only_that_subscriptions_lines() {
    let (_dir, db) = decided_october();
    let subscription_id = streamflix_decided(&db, Some("books"));

    assert_eq!(
        titles_with(&db, &only(subscription(&subscription_id))),
        ["STREAMFLIX WIEN 1010"]
    );
    assert_eq!(
        titles_with(&db, &only(subscription("other"))),
        Vec::<String>::new()
    );
}

#[test]
fn a_subscription_condition_without_a_choice_keeps_every_line() {
    let (_dir, db) = decided_october();

    assert_eq!(titles_with(&db, &only(subscription(""))).len(), 8);
}

#[test]
fn an_anv_item_condition_without_a_choice_keeps_every_anv_line_and_nothing_else() {
    let (_dir, db) = decided_october();
    streamflix_decided(&db, Some("books"));

    let kept = titles_with(&db, &only(anv_item("")));

    assert_eq!(kept, ["BUCHHANDLUNG SEITENWEISE", "STREAMFLIX WIEN 1010"]);
}

#[test]
fn an_anv_item_condition_without_a_choice_skips_subscriptions_that_count_under_no_item() {
    let (_dir, db) = decided_october();
    streamflix_decided(&db, None);

    let kept = titles_with(&db, &only(anv_item("")));

    assert_eq!(kept, ["BUCHHANDLUNG SEITENWEISE"]);
}

#[test]
fn no_receipt_keeps_the_anv_lines_without_a_linked_document() {
    let (_dir, db) = decided_october();

    assert_eq!(
        titles_with(&db, &only(LineCondition::NoReceipt)),
        ["BUCHHANDLUNG SEITENWEISE"]
    );
}

/// Inserts a document in `state` and a link from it to the line titled `title` of Private.
fn link_document(db: &Db, state: DocState, title: &str) {
    let line_id = line_titled(&lines_of(db, "account-1"), title).id.clone();
    let excluded_at = (state == DocState::Excluded).then_some(1);
    let document = DocumentRow {
        id: "doc-1".into(),
        state,
        file: "docs/inbox/doc-1.pdf".into(),
        original_name: "doc-1.pdf".into(),
        file_hash: "hash-1".into(),
        vendor_id: None,
        pay_date: None,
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
        excluded_at,
        exclude_reason: None,
        useful_life: None,
    };
    let link = LinkRow {
        id: "link-1".into(),
        document_id: "doc-1".into(),
        transaction_id: line_id,
        created_at: 1,
    };
    db.write(
        Op::new(
            "Insert",
            vec![
                Change::insert(documents_store::DOCUMENTS, &document).unwrap(),
                Change::insert(documents_store::LINKS, &link).unwrap(),
            ],
        ),
        Source::Seed,
    )
    .unwrap();
}

#[test]
fn no_receipt_drops_an_anv_line_once_a_document_is_linked() {
    let (_dir, db) = decided_october();
    link_document(&db, DocState::Draft, "BUCHHANDLUNG SEITENWEISE");

    let kept = titles_with(&db, &only(LineCondition::NoReceipt));

    assert_eq!(kept, Vec::<String>::new());
}

#[test]
fn no_receipt_keeps_an_anv_line_whose_only_document_is_excluded() {
    let (_dir, db) = decided_october();
    link_document(&db, DocState::Excluded, "BUCHHANDLUNG SEITENWEISE");

    let kept = titles_with(&db, &only(LineCondition::NoReceipt));

    assert_eq!(kept, ["BUCHHANDLUNG SEITENWEISE"]);
}

#[test]
fn no_receipt_keeps_a_subscription_charge_whose_subscription_has_an_item_and_no_document() {
    let (_dir, db) = decided_october();
    streamflix_decided(&db, Some("books"));

    let kept = titles_with(&db, &only(LineCondition::NoReceipt));

    assert_eq!(kept, ["BUCHHANDLUNG SEITENWEISE", "STREAMFLIX WIEN 1010"]);
}

#[test]
fn no_receipt_drops_a_subscription_charge_once_an_invoice_is_linked() {
    let (_dir, db) = decided_october();
    streamflix_decided(&db, Some("books"));
    link_document(&db, DocState::Draft, "STREAMFLIX WIEN 1010");

    let kept = titles_with(&db, &only(LineCondition::NoReceipt));

    assert_eq!(kept, ["BUCHHANDLUNG SEITENWEISE"]);
}

#[test]
fn no_receipt_ignores_a_subscription_charge_whose_subscription_counts_nowhere() {
    let (_dir, db) = decided_october();
    streamflix_decided(&db, None);

    let kept = titles_with(&db, &only(LineCondition::NoReceipt));

    assert_eq!(kept, ["BUCHHANDLUNG SEITENWEISE"]);
}

#[test]
fn item_choices_list_the_items_by_key_with_their_plain_labels() {
    let (_dir, db) = decided_october();

    let page = lines_of(&db, "account-1");

    let items = crate::rules::items(&db).unwrap();
    assert!(!items.is_empty());
    assert_eq!(
        page.items[0],
        FilterChoice {
            value: "books".into(),
            label: "Books".into(),
        }
    );
    assert_eq!(
        page.items
            .iter()
            .map(|c| (c.value.clone(), c.label.clone()))
            .collect::<Vec<_>>(),
        items
            .iter()
            .map(|i| (i.key.clone(), i.label.clone()))
            .collect::<Vec<_>>()
    );
}

#[test]
fn subscription_choices_list_the_subscriptions_by_id_with_their_names() {
    let (_dir, db) = decided_october();
    let subscription_id = streamflix_decided(&db, None);

    let page = lines_of(&db, "account-1");

    assert_eq!(
        page.subscriptions,
        [FilterChoice {
            value: subscription_id,
            label: "Streamflix".into(),
        }]
    );
}

#[test]
fn the_all_accounts_page_offers_the_same_item_and_subscription_choices() {
    let (_dir, db) = decided_october();
    streamflix_decided(&db, None);

    let all = page_of(&db, None, "", &LineFilter::default());
    let one = lines_of(&db, "account-1");

    assert_eq!(all.items, one.items);
    assert_eq!(all.subscriptions, one.subscriptions);
}

#[test]
fn line_statuses_travel_as_snake_case_words() {
    for (status, word) in [
        (LineStatus::Review, "review"),
        (LineStatus::Anv, "anv"),
        (LineStatus::Subscription, "subscription"),
        (LineStatus::Ignored, "ignored"),
        (LineStatus::Transfer, "transfer"),
    ] {
        assert_eq!(serde_json::to_value(status).unwrap(), word, "{word}");
    }
}
