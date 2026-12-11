use serde_json::json;

use super::*;
use crate::test_support::rules::{minimal_rules, set};

fn cents(value: serde_json::Value) -> Result<Cents, serde_json::Error> {
    serde_json::from_value(value)
}

fn german_ruleset() -> Ruleset {
    let mut rules = minimal_rules(2026);
    set(&mut rules, "/sections/0/de", json!({ "name": "Hauptteil" }));
    set(
        &mut rules,
        "/questions",
        json!([
            {
                "id": "days", "label": "Days", "help": "Days at home", "type": "integer",
                "unit": "days",
                "ask": {
                    "order": 1, "question": "How many days?", "hint": "See the calendar",
                    "de": { "question": "Wie viele Tage?", "hint": "Siehe Kalender" }
                },
                "de": { "label": "Tage", "help": "Tage zu Hause", "unit": "Tage" }
            },
            { "id": "plain", "label": "Plain", "help": "Only English", "type": "amount", "unit": "EUR" }
        ]),
    );
    set(
        &mut rules,
        "/items/0/de",
        json!({ "name": "Bücher", "note": "Fachbücher" }),
    );
    serde_json::from_value(rules).unwrap()
}

#[test]
fn display_texts_are_german_when_the_language_is_german_and_the_file_has_them() {
    let rules = german_ruleset();
    let (section, item) = (&rules.sections[0], &rules.items[0]);
    let (days, ask) = (
        &rules.questions[0],
        rules.questions[0].ask.as_ref().unwrap(),
    );

    crate::i18n::with_lang(Language::De, || {
        assert_eq!(section.display_name(), "Hauptteil");
        assert_eq!(item.display_name(), "Bücher");
        assert_eq!(days.display_label(), "Tage");
        assert_eq!(days.display_help(), Some("Tage zu Hause"));
        assert_eq!(days.display_unit(), Some("Tage"));
        assert_eq!(ask.display_question(), "Wie viele Tage?");
        assert_eq!(ask.display_hint(), Some("Siehe Kalender"));
    });
}

#[test]
fn display_texts_fall_back_to_english_without_a_german_text() {
    let rules = german_ruleset();
    let plain = &rules.questions[1];

    crate::i18n::with_lang(Language::De, || {
        assert_eq!(plain.display_label(), "Plain");
        assert_eq!(plain.display_help(), Some("Only English"));
        assert_eq!(plain.display_unit(), Some("EUR"));
    });

    let bare: Ruleset = serde_json::from_value(minimal_rules(2026)).unwrap();
    crate::i18n::with_lang(Language::De, || {
        assert_eq!(bare.sections[0].display_name(), "Main");
        assert_eq!(bare.items[0].display_name(), "Books");
    });
}

#[test]
fn a_partial_german_object_shows_german_only_where_it_has_a_text() {
    let mut rules = minimal_rules(2026);
    set(
        &mut rules,
        "/questions",
        json!([{
            "id": "days", "label": "Days", "help": "Days at home", "type": "integer",
            "de": { "label": "Tage" }
        }]),
    );
    let ruleset: Ruleset = serde_json::from_value(rules).unwrap();
    let question = &ruleset.questions[0];

    crate::i18n::with_lang(Language::De, || {
        assert_eq!(question.display_label(), "Tage");
        assert_eq!(question.display_help(), Some("Days at home"));
        assert_eq!(question.display_unit(), None);
    });
}

#[test]
fn display_texts_are_english_when_the_language_is_english() {
    let rules = german_ruleset();
    let (section, item) = (&rules.sections[0], &rules.items[0]);
    let (days, ask) = (
        &rules.questions[0],
        rules.questions[0].ask.as_ref().unwrap(),
    );

    crate::i18n::with_lang(Language::En, || {
        assert_eq!(section.display_name(), "Main");
        assert_eq!(item.display_name(), "Books");
        assert_eq!(days.display_label(), "Days");
        assert_eq!(days.display_help(), Some("Days at home"));
        assert_eq!(days.display_unit(), Some("days"));
        assert_eq!(ask.display_question(), "How many days?");
        assert_eq!(ask.display_hint(), Some("See the calendar"));
    });
}

#[test]
fn german_texts_round_trip_and_are_left_out_when_absent() {
    let rules = german_ruleset();
    let value = serde_json::to_value(&rules).unwrap();
    assert_eq!(
        value["items"][0]["de"],
        json!({ "name": "Bücher", "note": "Fachbücher" })
    );
    assert_eq!(value["questions"][0]["de"]["label"], json!("Tage"));
    assert!(value["questions"][1].get("de").is_none());

    let copy: Ruleset = serde_json::from_value(value).unwrap();
    assert_eq!(copy, rules);
}
#[test]
fn amounts_read_as_whole_cents() {
    for (input, expected) in [
        (json!(1000.00), 100_000),
        (json!(1000), 100_000),
        (json!(0), 0),
        (json!(0.07), 7),
        (json!(19.99), 1999),
        (json!(0.5), 50),
        (json!(132.0), 13_200),
    ] {
        assert_eq!(cents(input.clone()).unwrap(), Cents(expected), "{input}");
    }
}

#[test]
fn negative_amounts_and_fractions_of_a_cent_are_refused() {
    for input in [
        json!(-0.01),
        json!(-5),
        json!(1.005),
        json!(0.001),
        json!("12"),
    ] {
        assert!(cents(input.clone()).is_err(), "{input}");
    }
}

#[test]
fn amounts_write_back_as_euros() {
    assert_eq!(serde_json::to_value(Cents(1999)).unwrap(), json!(19.99));
    assert_eq!(serde_json::to_value(Cents(50)).unwrap(), json!(0.5));
}

#[test]
fn an_item_link_opens_only_as_an_http_or_https_address() {
    for (url, expected) in [
        ("https://example.com/law", Some("https://example.com/law")),
        ("http://example.com", Some("http://example.com")),
        ("file:///x", None),
        ("ftp://example.com", None),
        ("javascript:alert(1)", None),
        ("https://", None),
    ] {
        let mut rules = minimal_rules(2026);
        set(
            &mut rules,
            "/items/0/link",
            json!({ "label": "Demo law", "url": url }),
        );
        let ruleset: Ruleset = serde_json::from_value(rules).unwrap();
        let key = ruleset.items[0].key.clone();

        assert_eq!(ruleset.link_url(&key), expected, "{url}");
    }
}

#[test]
fn an_item_without_a_link_or_an_unknown_key_has_no_link_url() {
    let ruleset: Ruleset = serde_json::from_value(minimal_rules(2026)).unwrap();
    let key = ruleset.items[0].key.clone();

    assert_eq!(ruleset.link_url(&key), None);
    assert_eq!(ruleset.link_url("no-such-item"), None);
}

#[test]
fn unverified_items_and_rates_are_counted_together() {
    let mut rules = minimal_rules(2026);
    set(&mut rules, "/items/0/verified", json!(false));
    set(
        &mut rules,
        "/rates",
        json!({ "kilometergeld": [
            { "vehicle": "car", "perKm": 0.5, "from": "2026-01-01", "to": "2026-06-30", "verified": false },
            { "vehicle": "car", "perKm": 0.5, "from": "2026-07-01", "to": "2026-12-31" }
        ]}),
    );
    let ruleset: Ruleset = serde_json::from_value(rules).unwrap();
    assert_eq!(ruleset.unverified_count(), 2);

    let verified: Ruleset = serde_json::from_value(minimal_rules(2026)).unwrap();
    assert_eq!(verified.unverified_count(), 0);
}
