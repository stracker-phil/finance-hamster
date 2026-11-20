use serde_json::json;

use super::url::{parse, to_url};
use super::*;
use crate::error::ErrorKind;
use crate::search::DocumentsTab;
use crate::statements::line_filter::{AmountOp, DateOp, Direction, LineCondition, LineFilter};
use crate::year::page::AttentionKind;
use place::YearView;

const TEST_SCHEME: &str = "finance-hamster";

fn link(place: Place) -> Link {
    Link {
        profile: "p1".into(),
        place,
        filter: String::new(),
    }
}

fn with_filter(place: Place, filter: &str) -> Link {
    Link {
        filter: filter.into(),
        ..link(place)
    }
}

fn conditions() -> Vec<LineCondition> {
    vec![
        LineCondition::Account {
            ids: vec!["acc-1".into(), "acc-2".into()],
        },
        LineCondition::Amount {
            op: AmountOp::Above,
            value: "12,50".into(),
        },
        LineCondition::Date {
            op: DateOp::LastDays,
            value: "30".into(),
        },
        LineCondition::Direction {
            value: Direction::Outgoing,
        },
        LineCondition::AnvItem {
            value: "tools".into(),
        },
        LineCondition::Subscription {
            value: "sub-1".into(),
        },
        LineCondition::NoReceipt,
        LineCondition::NotIgnored,
    ]
}

fn every_place() -> Vec<Place> {
    vec![
        Place::Today,
        Place::Subscriptions {
            subscription_id: None,
        },
        Place::Subscriptions {
            subscription_id: Some("sub-9".into()),
        },
        Place::Statements { year: None },
        Place::Statements { year: Some(2024) },
        Place::Documents { tab: None },
        Place::Documents {
            tab: Some(DocumentsTab::Invoices),
        },
        Place::Documents {
            tab: Some(DocumentsTab::Statements),
        },
        Place::Documents {
            tab: Some(DocumentsTab::Payslips),
        },
        Place::Documents {
            tab: Some(DocumentsTab::Other),
        },
        Place::Statement {
            statement_id: "st-7".into(),
        },
        Place::Other {
            other_id: "ot-3".into(),
        },
        Place::Payslip {
            payslip_id: "ps-4".into(),
        },
        Place::Review {
            line_id: None,
            account_id: None,
        },
        Place::Review {
            line_id: Some("line-5".into()),
            account_id: Some("acc-1".into()),
        },
        Place::Account {
            account_id: Some("acc-1".into()),
            statement_id: None,
            line_filter: None,
        },
        Place::Account {
            account_id: None,
            statement_id: None,
            line_filter: None,
        },
        Place::Account {
            account_id: Some("acc-1".into()),
            statement_id: Some("st-7".into()),
            line_filter: Some(LineFilter {
                open: true,
                conditions: Vec::new(),
            }),
        },
        Place::Account {
            account_id: None,
            statement_id: None,
            line_filter: Some(LineFilter {
                open: false,
                conditions: conditions(),
            }),
        },
        Place::Account {
            account_id: Some("acc-2".into()),
            statement_id: Some("st-8".into()),
            line_filter: Some(LineFilter {
                open: true,
                conditions: conditions(),
            }),
        },
        Place::Year {
            year: 2025,
            attention: None,
            view: None,
        },
        Place::Year {
            year: 2025,
            attention: Some(AttentionKind::MissingInvoice),
            view: Some(YearView::Finanzonline),
        },
        Place::Year {
            year: 2023,
            attention: Some(AttentionKind::ChangedSinceClosing),
            view: Some(YearView::Months),
        },
        Place::Year {
            year: 2024,
            attention: None,
            view: Some(YearView::Categories),
        },
        Place::Document {
            document_id: "doc-1".into(),
            year: None,
        },
        Place::Document {
            document_id: "doc-1".into(),
            year: Some(2025),
        },
        Place::Log { year: 2025 },
        Place::Archive { year: 2022 },
    ]
}

fn parse_error(text: &str) -> ErrorKind {
    parse(TEST_SCHEME, text).expect_err(text).kind()
}

#[test]
fn every_place_round_trips_through_its_url() {
    for place in every_place() {
        let original = link(place);
        let url = to_url(TEST_SCHEME, &original);
        assert_eq!(parse(TEST_SCHEME, &url).unwrap(), original, "{url}");
    }
}

#[test]
fn filter_text_survives_spaces_umlauts_and_reserved_characters() {
    for filter in [
        "amazon prime",
        "Büro Größe",
        "a&b",
        "what?",
        "tag#1",
        "a=b&c=d?e#f",
        "100% + more",
        "  padded  ",
    ] {
        for place in [
            Place::Today,
            Place::Year {
                year: 2025,
                attention: None,
                view: Some(YearView::Months),
            },
            Place::Account {
                account_id: None,
                statement_id: None,
                line_filter: Some(LineFilter {
                    open: true,
                    conditions: vec![LineCondition::NoReceipt],
                }),
            },
        ] {
            let original = with_filter(place, filter);
            let url = to_url(TEST_SCHEME, &original);
            assert_eq!(parse(TEST_SCHEME, &url).unwrap(), original, "{filter:?}");
        }
    }
}

#[test]
fn a_link_without_a_filter_parses_to_an_empty_filter() {
    let parsed = parse(TEST_SCHEME, "finance-hamster://p1/log/2025").unwrap();
    assert_eq!(parsed.filter, "");
}

#[test]
fn an_empty_filter_adds_no_query() {
    assert_eq!(
        to_url(TEST_SCHEME, &link(Place::Log { year: 2025 })),
        "finance-hamster://p1/log/2025"
    );
}

#[test]
fn an_account_link_for_all_accounts_has_no_account_id_and_the_word_all() {
    let all = link(Place::Account {
        account_id: None,
        statement_id: None,
        line_filter: None,
    });
    assert_eq!(
        to_url(TEST_SCHEME, &all),
        "finance-hamster://p1/account/all"
    );
    assert_eq!(
        parse(TEST_SCHEME, "finance-hamster://p1/account/all").unwrap(),
        all
    );
}

#[test]
fn a_line_filter_with_only_the_open_toggle_round_trips_without_conditions() {
    let open_only = link(Place::Account {
        account_id: Some("acc-1".into()),
        statement_id: None,
        line_filter: Some(LineFilter {
            open: true,
            conditions: Vec::new(),
        }),
    });
    let url = to_url(TEST_SCHEME, &open_only);
    assert_eq!(url, "finance-hamster://p1/account/acc-1?open=1");
    assert_eq!(parse(TEST_SCHEME, &url).unwrap(), open_only);
}

#[test]
fn a_line_filter_with_nothing_set_is_left_out() {
    let empty = link(Place::Account {
        account_id: Some("acc-1".into()),
        statement_id: None,
        line_filter: Some(LineFilter::default()),
    });
    let url = to_url(TEST_SCHEME, &empty);
    assert_eq!(url, "finance-hamster://p1/account/acc-1");
    assert_eq!(
        parse(TEST_SCHEME, &url).unwrap(),
        link(Place::Account {
            account_id: Some("acc-1".into()),
            statement_id: None,
            line_filter: None,
        })
    );
}

#[test]
fn urls_have_a_stable_format() {
    for (original, expected) in [
        (link(Place::Today), "finance-hamster://p1/today"),
        (
            link(Place::Subscriptions {
                subscription_id: Some("sub-9".into()),
            }),
            "finance-hamster://p1/subscriptions/sub-9",
        ),
        (
            link(Place::Statements { year: Some(2024) }),
            "finance-hamster://p1/statements?year=2024",
        ),
        (
            link(Place::Documents {
                tab: Some(DocumentsTab::Payslips),
            }),
            "finance-hamster://p1/documents/payslips",
        ),
        (
            link(Place::Statement {
                statement_id: "st-7".into(),
            }),
            "finance-hamster://p1/statement/st-7",
        ),
        (
            link(Place::Other {
                other_id: "ot-3".into(),
            }),
            "finance-hamster://p1/other/ot-3",
        ),
        (
            link(Place::Payslip {
                payslip_id: "ps-4".into(),
            }),
            "finance-hamster://p1/payslip/ps-4",
        ),
        (
            link(Place::Review {
                line_id: Some("line-5".into()),
                account_id: Some("acc-1".into()),
            }),
            "finance-hamster://p1/review?line=line-5&account=acc-1",
        ),
        (
            link(Place::Year {
                year: 2025,
                attention: None,
                view: Some(YearView::Finanzonline),
            }),
            "finance-hamster://p1/year/2025?view=finanzonline",
        ),
        (
            link(Place::Year {
                year: 2025,
                attention: Some(AttentionKind::MissingInvoice),
                view: None,
            }),
            "finance-hamster://p1/year/2025?attention=missing_invoice",
        ),
        (
            link(Place::Document {
                document_id: "doc-1".into(),
                year: Some(2025),
            }),
            "finance-hamster://p1/document/doc-1?year=2025",
        ),
        (
            link(Place::Archive { year: 2022 }),
            "finance-hamster://p1/archive/2022",
        ),
        (
            with_filter(
                Place::Account {
                    account_id: Some("acc-1".into()),
                    statement_id: None,
                    line_filter: Some(LineFilter {
                        open: true,
                        conditions: Vec::new(),
                    }),
                },
                "amazon",
            ),
            "finance-hamster://p1/account/acc-1?open=1&q=amazon",
        ),
    ] {
        assert_eq!(to_url(TEST_SCHEME, &original), expected, "{original:?}");
    }
}

#[test]
fn the_scheme_comes_from_the_caller() {
    assert_eq!(
        to_url("finance-hamster-debug", &link(Place::Today)),
        "finance-hamster-debug://p1/today"
    );
}

#[test]
fn an_empty_path_opens_today() {
    for text in [
        "finance-hamster://p1",
        "finance-hamster://p1/",
        "  finance-hamster://p1/today\n",
    ] {
        assert_eq!(
            parse(TEST_SCHEME, text).unwrap(),
            link(Place::Today),
            "{text}"
        );
    }
}

#[test]
fn parse_refuses_what_is_not_a_hamster_link() {
    for text in [
        "",
        "not a url",
        "https://p1/today",
        "finance-hamster-debug://p1/today",
        "finance-hamster:///today",
        "finance-hamster:today",
        "finance-hamster://p1/nowhere",
        "finance-hamster://p1/statement",
        "finance-hamster://p1/other",
        "finance-hamster://p1/payslip",
        "finance-hamster://p1/account",
        "finance-hamster://p1/document",
        "finance-hamster://p1/year",
        "finance-hamster://p1/year/last",
        "finance-hamster://p1/log",
        "finance-hamster://p1/log/soon",
        "finance-hamster://p1/archive/2x",
        "finance-hamster://p1/statements?year=all",
        "finance-hamster://p1/document/doc-1?year=now",
        "finance-hamster://p1/account/acc-1?where=not-json",
        "finance-hamster://p1/account/acc-1?where=%5B%7B%22kind%22%3A%22nope%22%7D%5D",
    ] {
        assert_eq!(parse_error(text), ErrorKind::InvalidInput, "{text:?}");
    }
}

#[test]
fn unknown_view_attention_and_tab_words_are_dropped() {
    assert_eq!(
        parse(
            TEST_SCHEME,
            "finance-hamster://p1/year/2025?view=sideways&attention=boredom"
        )
        .unwrap(),
        link(Place::Year {
            year: 2025,
            attention: None,
            view: None,
        })
    );
    assert_eq!(
        parse(TEST_SCHEME, "finance-hamster://p1/documents/receipts").unwrap(),
        link(Place::Documents { tab: None })
    );
}

#[test]
fn an_open_flag_other_than_one_does_not_filter() {
    assert_eq!(
        parse(TEST_SCHEME, "finance-hamster://p1/account/acc-1?open=0").unwrap(),
        link(Place::Account {
            account_id: Some("acc-1".into()),
            statement_id: None,
            line_filter: None,
        })
    );
}

#[test]
fn the_profile_is_the_host() {
    let parsed = parse(TEST_SCHEME, "finance-hamster://alex/today").unwrap();
    assert_eq!(parsed.profile, "alex");
}

#[test]
fn here_is_unknown_until_the_window_says_where_it_is() {
    let here = Here::default();
    assert_eq!(*here.0.lock_unpoisoned(), None);
    here.set(Place::Today, "rent".into(), "Today".into());
    assert_eq!(
        *here.0.lock_unpoisoned(),
        Some((Place::Today, "rent".to_string(), "Today".to_string()))
    );
}

#[test]
fn markdown_wraps_the_title_and_url_as_a_link() {
    let url = "finance-hamster://p1/year/2025?view=months";
    for (title, expected) in [
        ("Tax year 2025", format!("[Tax year 2025]({url})")),
        ("Größe Überweisung", format!("[Größe Überweisung]({url})")),
        ("Rent [May]", format!("[Rent (May)]({url})")),
        ("[a] ]b[", format!("[(a) )b(]({url})")),
        ("", format!("[]({url})")),
    ] {
        assert_eq!(markdown(title, url), expected, "{title:?}");
    }
}

#[test]
fn a_here_link_serializes_with_url_title_and_markdown() {
    let here = HereLink {
        url: "finance-hamster://p1/today".into(),
        title: "Today".into(),
        markdown: "[Today](finance-hamster://p1/today)".into(),
    };
    assert_eq!(
        serde_json::to_value(&here).unwrap(),
        json!({
            "url": "finance-hamster://p1/today",
            "title": "Today",
            "markdown": "[Today](finance-hamster://p1/today)"
        })
    );
}

#[test]
fn places_and_links_use_camel_case_on_the_wire() {
    assert_eq!(
        serde_json::to_value(Place::Today).unwrap(),
        json!({ "page": "today" })
    );
    assert_eq!(
        serde_json::to_value(with_filter(
            Place::Year {
                year: 2025,
                attention: Some(AttentionKind::Draft),
                view: Some(YearView::Finanzonline),
            },
            "rent"
        ))
        .unwrap(),
        json!({
            "profile": "p1",
            "place": {
                "page": "year",
                "year": 2025,
                "attention": "draft",
                "view": "finanzonline"
            },
            "filter": "rent"
        })
    );
    assert_eq!(
        serde_json::to_value(Place::Account {
            account_id: Some("acc-1".into()),
            statement_id: Some("st-7".into()),
            line_filter: None,
        })
        .unwrap(),
        json!({
            "page": "account",
            "accountId": "acc-1",
            "statementId": "st-7",
            "lineFilter": null
        })
    );
}
