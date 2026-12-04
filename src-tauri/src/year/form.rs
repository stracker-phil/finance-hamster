//! Where FinanzOnline's L1 form (Arbeitnehmerveranlagung) asks for each Kennzahl: its tab, the heading above it
//! and the order within (ADR 0114, `docs/finanzonline.md`). Tab and heading names stay in FinanzOnline's German
//! in both languages (ADR 0052).

use serde::Serialize;
use ts_rs::TS;

struct Tab {
    /// The tab's place in the form's row of tabs, from 1.
    step: u32,
    title: &'static str,
    groups: &'static [Group],
}

struct Group {
    title: &'static str,
    kz: &'static [&'static str],
}

const WK_WITHOUT_PAUSCHALE: &str = "Werbungskosten ohne Anrechnung auf das Werbungskostenpauschale";
const WK_WITH_PAUSCHALE: &str = "Werbungskosten mit Anrechnung auf das Werbungskostenpauschale";

/// The tabs that ask for amounts, in the form's order; Persönliche Daten, Kinder and Zusammenfassung ask for none.
const FORM: &[Tab] = &[
    Tab {
        step: 2,
        title: "Allgemeine Daten",
        groups: &[
            Group {
                title: "Anzahl (inländischer) Arbeitgeber*in /pensionsauszahlender Stellen",
                kz: &["725"],
            },
            Group {
                title: "Freibetragsbescheid",
                kz: &["449"],
            },
        ],
    },
    Tab {
        step: 3,
        title: "Pendlerpauschale/-euro, Werbungskosten",
        groups: &[
            Group {
                title: "Pendlerpauschale / Pendlereuro",
                kz: &["718", "916"],
            },
            Group {
                title: WK_WITHOUT_PAUSCHALE,
                kz: &["717", "158", "274"],
            },
            Group {
                title: WK_WITH_PAUSCHALE,
                kz: &[
                    "169", "719", "720", "721", "722", "300", "723", "159", "724",
                ],
            },
            Group {
                title: "Berufsgruppenpauschale",
                kz: &["437", "438"],
            },
        ],
    },
    Tab {
        step: 4,
        title: "Außergewöhnliche Belastungen",
        groups: &[
            Group {
                title: "Außergewöhnliche Belastungen mit Selbstbehalt",
                kz: &["730", "731", "734", "735"],
            },
            Group {
                title: "Außergewöhnliche Belastungen ohne Selbstbehalt",
                kz: &["475"],
            },
        ],
    },
    Tab {
        step: 5,
        title: "Außergewöhnliche Belastungen bei Behinderung",
        groups: &[
            Group {
                title: "Eigene Behinderung",
                kz: &["435", "476", "439"],
            },
            Group {
                title: "Behinderung Partner*in",
                kz: &["436", "417", "418"],
            },
        ],
    },
    Tab {
        step: 6,
        title: "Sonderausgaben",
        groups: &[Group {
            title: "Sonderausgaben",
            kz: &["460", "280"],
        }],
    },
    Tab {
        step: 8,
        title: "International",
        groups: &[
            Group {
                title: "Einkünfte aus nichtselbständiger Arbeit, für die Österreich das Besteuerungsrecht zusteht",
                kz: &["359", "183", "377", "187", "154", "544"],
            },
            Group {
                title: "Entlastung von der Auslandssteuer durch die ausländische Steuerverwaltung",
                kz: &["775"],
            },
            Group {
                title: "Progressionsvorbehalt bei Auslandseinkünften",
                kz: &["453", "184", "493", "791"],
            },
            Group {
                title: "Start-Up-Mitarbeiterbeteiligung (§ 67a)",
                kz: &["188"],
            },
        ],
    },
];

/// One tab of the form with the Kennzahlen the year files there.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct FilingTab {
    /// The tab's place in the form, from 1; None for Kennzahlen the form table doesn't know.
    pub step: Option<u32>,
    /// `Pendlerpauschale/-euro, Werbungskosten`.
    pub title: String,
    pub groups: Vec<FilingGroup>,
}

/// A heading within a tab and the Kennzahlen under it, as the form orders them.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct FilingGroup {
    pub title: String,
    /// What the form asks around this heading that Hamster doesn't track.
    pub note: Option<String>,
    /// Item keys.
    pub keys: Vec<String>,
}

fn group_note(title: &str) -> Option<String> {
    match title {
        WK_WITHOUT_PAUSCHALE => Some(crate::tr!(
            "The Telearbeitspauschale comes from the payslip (L16); don't enter it here.",
            "Das Telearbeitspauschale kommt aus dem Lohnzettel (L16); hier nicht eintragen."
        )),
        WK_WITH_PAUSCHALE => Some(crate::tr!(
            "Above these, FinanzOnline asks for your exact occupation (such as cook or shop assistant; employee isn't enough).",
            "Davor fragt FinanzOnline nach der genauen Bezeichnung deiner beruflichen Tätigkeit (etwa Koch oder Verkäuferin; Angestellte reicht nicht)."
        )),
        _ => None,
    }
}

/// `items` (key and Kennzahl) placed in the form's tabs and headings, in its order; Kennzahlen the form table
/// doesn't know follow in a last tab, by number.
pub fn place(items: &[(&str, &str)]) -> Vec<FilingTab> {
    let mut tabs: Vec<FilingTab> = FORM
        .iter()
        .filter_map(|tab| {
            let groups: Vec<FilingGroup> = tab
                .groups
                .iter()
                .filter_map(|group| {
                    let keys: Vec<String> = group
                        .kz
                        .iter()
                        .flat_map(|kz| items.iter().filter(move |(_, k)| k == kz))
                        .map(|(key, _)| key.to_string())
                        .collect();
                    (!keys.is_empty()).then(|| FilingGroup {
                        title: group.title.to_string(),
                        note: group_note(group.title),
                        keys,
                    })
                })
                .collect();
            (!groups.is_empty()).then(|| FilingTab {
                step: Some(tab.step),
                title: tab.title.to_string(),
                groups,
            })
        })
        .collect();
    let known = |kz: &str| {
        FORM.iter()
            .any(|t| t.groups.iter().any(|g| g.kz.contains(&kz)))
    };
    let mut other: Vec<(u32, &str)> = items
        .iter()
        .filter(|(_, kz)| !known(kz))
        .map(|(key, kz)| (kz.parse().unwrap_or(u32::MAX), *key))
        .collect();
    other.sort();
    if !other.is_empty() {
        tabs.push(FilingTab {
            step: None,
            title: crate::tr!("Other Kennzahlen", "Weitere Kennzahlen"),
            groups: vec![FilingGroup {
                title: String::new(),
                note: None,
                keys: other.into_iter().map(|(_, key)| key.to_string()).collect(),
            }],
        });
    }
    tabs
}

/// The keys of `tabs` in their order.
pub fn order(tabs: &[FilingTab]) -> Vec<String> {
    tabs.iter()
        .flat_map(|t| t.groups.iter().flat_map(|g| g.keys.iter().cloned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::i18n::with_lang;
    use crate::settings::Language;

    const WITH_PAUSCHALE: &str = "Werbungskosten mit Anrechnung auf das Werbungskostenpauschale";
    const WITHOUT_PAUSCHALE: &str =
        "Werbungskosten ohne Anrechnung auf das Werbungskostenpauschale";

    fn keys_in_order(items: &[(&str, &str)]) -> Vec<String> {
        order(&place(items))
    }

    #[test]
    fn nothing_to_place_gives_no_tabs() {
        assert_eq!(place(&[]), Vec::<FilingTab>::new());
        assert_eq!(order(&[]), Vec::<String>::new());
    }

    #[test]
    fn kennzahlen_follow_the_forms_order_across_its_groups_whatever_the_input_order() {
        let items = [("a", "724"), ("b", "169"), ("c", "274"), ("d", "718")];

        assert_eq!(keys_in_order(&items), ["d", "c", "b", "a"]);
    }

    #[test]
    fn kennzahlen_follow_the_forms_order_within_a_group() {
        let items = [
            ("c", "722"),
            ("a", "169"),
            ("d", "724"),
            ("b", "720"),
            ("e", "159"),
        ];

        assert_eq!(keys_in_order(&items), ["a", "b", "c", "e", "d"]);
    }

    #[test]
    fn tabs_follow_the_forms_steps_even_where_the_numbers_run_the_other_way() {
        let items = [("i", "775"), ("s", "280"), ("w", "720"), ("g", "725")];

        let steps: Vec<Option<u32>> = place(&items).iter().map(|t| t.step).collect();

        assert_eq!(steps, [Some(2), Some(3), Some(6), Some(8)]);
        assert_eq!(keys_in_order(&items), ["g", "w", "s", "i"]);
    }

    #[test]
    fn each_kennzahl_sits_under_its_tab_and_heading() {
        let tabs = place(&[("c", "718"), ("w", "274"), ("a", "724")]);

        let placed: Vec<(Option<u32>, &str, Vec<(&str, Vec<&str>)>)> = tabs
            .iter()
            .map(|tab| {
                let groups = tab
                    .groups
                    .iter()
                    .map(|g| {
                        (
                            g.title.as_str(),
                            g.keys.iter().map(String::as_str).collect(),
                        )
                    })
                    .collect();
                (tab.step, tab.title.as_str(), groups)
            })
            .collect();
        assert_eq!(
            placed,
            [(
                Some(3),
                "Pendlerpauschale/-euro, Werbungskosten",
                vec![
                    ("Pendlerpauschale / Pendlereuro", vec!["c"]),
                    (WITHOUT_PAUSCHALE, vec!["w"]),
                    (WITH_PAUSCHALE, vec!["a"]),
                ]
            )]
        );
    }

    #[test]
    fn groups_and_tabs_without_a_kennzahl_are_left_out() {
        let tabs = place(&[("s", "460")]);

        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].step, Some(6));
        assert_eq!(tabs[0].title, "Sonderausgaben");
        assert_eq!(tabs[0].groups.len(), 1);
        assert_eq!(tabs[0].groups[0].keys, ["s"]);
    }

    #[test]
    fn the_two_werbungskosten_headings_carry_a_note_and_the_others_none() {
        let tabs = place(&[("c", "718"), ("w", "274"), ("a", "724")]);

        let notes: Vec<(&str, bool)> = tabs[0]
            .groups
            .iter()
            .map(|g| (g.title.as_str(), g.note.is_some()))
            .collect();
        assert_eq!(
            notes,
            [
                ("Pendlerpauschale / Pendlereuro", false),
                (WITHOUT_PAUSCHALE, true),
                (WITH_PAUSCHALE, true),
            ]
        );
    }

    #[test]
    fn the_note_of_a_heading_is_in_the_language_of_the_page() {
        let note = |lang| {
            with_lang(lang, || {
                place(&[("a", "724")])[0].groups[0].note.clone().unwrap()
            })
        };

        assert_eq!(
            note(Language::En),
            "Above these, FinanzOnline asks for your exact occupation (such as cook or shop assistant; employee isn't enough)."
        );
        assert_eq!(
            note(Language::De),
            "Davor fragt FinanzOnline nach der genauen Bezeichnung deiner beruflichen Tätigkeit (etwa Koch oder Verkäuferin; Angestellte reicht nicht)."
        );
    }

    #[test]
    fn unknown_kennzahlen_follow_in_a_last_tab_by_number() {
        let items = [
            ("big", "1000"),
            ("a", "724"),
            ("mid", "999"),
            ("small", "99"),
            ("s", "460"),
        ];

        let tabs = place(&items);

        assert_eq!(keys_in_order(&items), ["a", "s", "small", "mid", "big"]);
        let last = tabs.last().unwrap();
        assert_eq!(last.step, None);
        assert_eq!(last.title, "Other Kennzahlen");
        assert_eq!(
            last.groups,
            [FilingGroup {
                title: String::new(),
                note: None,
                keys: vec!["small".into(), "mid".into(), "big".into()],
            }]
        );
    }

    #[test]
    fn the_last_tab_is_named_in_the_language_of_the_page() {
        let title = |lang| with_lang(lang, || place(&[("x", "99")])[0].title.clone());

        assert_eq!(title(Language::En), "Other Kennzahlen");
        assert_eq!(title(Language::De), "Weitere Kennzahlen");
    }

    #[test]
    fn a_number_that_is_no_number_goes_to_the_end_of_the_last_tab() {
        let items = [("odd", "abc"), ("n", "99")];

        assert_eq!(keys_in_order(&items), ["n", "odd"]);
    }

    #[test]
    fn only_unknown_kennzahlen_give_only_the_last_tab() {
        let tabs = place(&[("x", "99")]);

        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].step, None);
    }

    #[test]
    fn two_items_with_the_same_kennzahl_are_both_kept_in_input_order() {
        let known = [("first", "720"), ("second", "720"), ("other", "169")];
        let unknown = [("first", "99"), ("second", "99")];

        assert_eq!(keys_in_order(&known), ["other", "first", "second"]);
        assert_eq!(keys_in_order(&unknown), ["first", "second"]);
    }

    #[test]
    fn a_tab_serializes_with_camel_case_fields_and_a_null_step_for_the_last_one() {
        let tabs = place(&[("s", "460"), ("x", "99")]);

        assert_eq!(
            serde_json::to_value(&tabs).unwrap(),
            json!([
                {
                    "step": 6,
                    "title": "Sonderausgaben",
                    "groups": [{ "title": "Sonderausgaben", "note": null, "keys": ["s"] }]
                },
                {
                    "step": null,
                    "title": "Other Kennzahlen",
                    "groups": [{ "title": "", "note": null, "keys": ["x"] }]
                }
            ])
        );
    }
}
