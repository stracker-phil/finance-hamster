use serde_json::json;

use super::Cents;
use super::items::{EstimateRule, Evidence, Item};
use crate::settings::Language;

fn item_with(kind: &str, evidence: Option<&str>) -> Item {
    let mut item = json!({
        "key": "books", "kz": "720", "name": "Books", "section": "main", "kind": kind
    });
    if let Some(evidence) = evidence {
        item["evidence"] = json!(evidence);
    }
    serde_json::from_value(item).unwrap()
}

fn item_json(extra: serde_json::Value) -> Item {
    let mut item = json!({
        "key": "books", "kz": "720", "name": "Fachliteratur", "section": "main", "kind": "documents"
    });
    item.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    serde_json::from_value(item).unwrap()
}

#[test]
fn an_item_label_falls_back_to_its_name() {
    let item = item_json(json!({ "de": { "name": "Fachbücher" } }));

    for (language, expected) in [
        (Language::En, "Fachliteratur"),
        (Language::De, "Fachbücher"),
    ] {
        crate::i18n::with_lang(language, || {
            assert_eq!(item.display_label(), expected, "{language:?}");
        });
    }
}

#[test]
fn an_item_label_is_german_only_when_the_file_has_a_german_label() {
    let with_german = item_json(json!({
        "label": "Books", "de": { "name": "Fachbücher", "label": "Bücher" }
    }));
    let english_only = item_json(json!({ "label": "Books", "de": { "name": "Fachbücher" } }));

    crate::i18n::with_lang(Language::En, || {
        assert_eq!(with_german.display_label(), "Books");
    });
    crate::i18n::with_lang(Language::De, || {
        assert_eq!(with_german.display_label(), "Bücher");
        assert_eq!(english_only.display_label(), "Books");
    });
}

#[test]
fn item_examples_are_german_when_the_language_is_german_and_the_file_has_them() {
    let item = item_json(json!({
        "examples": "Laptop, monitor", "de": { "examples": "Laptop, Bildschirm" }
    }));

    crate::i18n::with_lang(Language::En, || {
        assert_eq!(item.display_examples(), Some("Laptop, monitor"));
    });
    crate::i18n::with_lang(Language::De, || {
        assert_eq!(item.display_examples(), Some("Laptop, Bildschirm"));
    });
}

#[test]
fn item_examples_fall_back_to_the_ask_hint_and_then_to_nothing() {
    let hinted = item_json(json!({
        "ask": {
            "order": 1, "question": "Books?", "hint": "Contract or device",
            "de": { "hint": "Vertrag oder Gerät" }
        }
    }));
    let both = item_json(json!({
        "examples": "Laptop", "ask": { "order": 1, "question": "Books?", "hint": "Contract" }
    }));
    let bare = item_json(json!({}));

    crate::i18n::with_lang(Language::En, || {
        assert_eq!(hinted.display_examples(), Some("Contract or device"));
        assert_eq!(both.display_examples(), Some("Laptop"));
        assert_eq!(bare.display_examples(), None);
    });
    crate::i18n::with_lang(Language::De, || {
        assert_eq!(hinted.display_examples(), Some("Vertrag oder Gerät"));
    });
}

#[test]
fn an_item_note_is_german_when_available_and_english_otherwise() {
    let with_german =
        item_json(json!({ "note": "Keep receipts", "de": { "note": "Belege aufheben" } }));
    let english_only = item_json(json!({ "note": "Keep receipts" }));
    let bare = item_json(json!({}));

    crate::i18n::with_lang(Language::En, || {
        assert_eq!(with_german.display_note(), Some("Keep receipts"));
    });
    crate::i18n::with_lang(Language::De, || {
        assert_eq!(with_german.display_note(), Some("Belege aufheben"));
        assert_eq!(english_only.display_note(), Some("Keep receipts"));
        assert_eq!(bare.display_note(), None);
    });
}

#[test]
fn item_label_and_examples_round_trip_and_are_left_out_when_absent() {
    let item = item_json(json!({
        "label": "Books", "examples": "Novels",
        "de": { "label": "Bücher", "examples": "Romane" }
    }));
    let value = serde_json::to_value(&item).unwrap();
    assert_eq!(value["label"], json!("Books"));
    assert_eq!(value["examples"], json!("Novels"));
    assert_eq!(
        value["de"],
        json!({ "label": "Bücher", "examples": "Romane" })
    );
    assert_eq!(serde_json::from_value::<Item>(value).unwrap(), item);

    let bare = serde_json::to_value(item_json(json!({}))).unwrap();
    assert!(bare.get("label").is_none());
    assert!(bare.get("examples").is_none());
}

#[test]
fn a_per_unit_reduction_reads_from_json() {
    let rule: EstimateRule = serde_json::from_value(json!({
        "type": "reduceByPerUnit", "question": "days", "perUnit": 3.00, "maxUnits": 100
    }))
    .unwrap();

    assert_eq!(
        rule,
        EstimateRule::ReduceByPerUnit {
            question: "days".into(),
            per_unit: Cents(300),
            max_units: 100,
        }
    );
}

#[test]
fn evidence_defaults_to_required() {
    assert_eq!(item_with("documents", None).evidence(), Evidence::Required);
    assert_eq!(item_with("amount", None).evidence(), Evidence::Required);
}

#[test]
fn evidence_follows_the_file_for_ordinary_items() {
    for (text, expected) in [
        ("required", Evidence::Required),
        ("optional", Evidence::Optional),
        ("none", Evidence::None),
    ] {
        assert_eq!(
            item_with("trips", Some(text)).evidence(),
            expected,
            "{text}"
        );
    }
}

#[test]
fn an_item_reported_by_others_never_needs_evidence() {
    assert_eq!(
        item_with("reportedByOthers", None).evidence(),
        Evidence::None
    );
    assert_eq!(
        item_with("reportedByOthers", Some("required")).evidence(),
        Evidence::None
    );
}

#[test]
fn items_are_visible_and_verified_unless_the_file_says_otherwise() {
    let item = item_with("documents", None);
    assert!(item.visible);
    assert!(item.verified);
}
