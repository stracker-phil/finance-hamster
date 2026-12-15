use super::*;
use crate::i18n::with_lang;
use crate::settings::Language;
use crate::test_support::temp_config_dir;
use std::collections::HashSet;

/// The list with no shortcut of the owner's, in `language`.
fn listed_in(language: Language) -> Vec<CommandInfo> {
    let dir = temp_config_dir();
    let keys = keys::Keybindings::open(dir.path());
    with_lang(language, || list_with(&keys))
}

fn ids() -> Vec<&'static str> {
    bus().infos().map(|(id, _)| id).collect()
}

#[test]
fn titles_are_listed_in_the_current_language() {
    let title = |language, id: &str| {
        listed_in(language)
            .into_iter()
            .find(|c| c.id == id)
            .map(|c| c.title)
    };
    assert_eq!(title(Language::En, "edit:undo").as_deref(), Some("Undo"));
    assert_eq!(
        title(Language::De, "edit:undo").as_deref(),
        Some("Widerrufen")
    );
    assert_eq!(
        title(Language::De, "app:settings").as_deref(),
        Some("Einstellungen …")
    );
}

#[test]
fn every_command_has_a_title_in_both_languages() {
    for (id, info) in bus().infos() {
        assert!(!info.title.en.is_empty(), "{id}");
        assert!(!info.title.de.is_empty(), "{id}");
    }
}

#[test]
fn command_ids_are_unique() {
    let unique: HashSet<&str> = ids().into_iter().collect();
    assert_eq!(unique.len(), registrations().len());
}

#[test]
fn accelerators_are_unique() {
    let keys: Vec<&str> = ids()
        .into_iter()
        .filter_map(|id| defaults().of(id))
        .collect();
    let unique: HashSet<&str> = keys.iter().copied().collect();
    assert_eq!(unique.len(), keys.len());
}

#[test]
fn copy_link_is_a_page_command_listed_with_its_shortcut() {
    let listed = listed_in(Language::En);
    let info = listed.iter().find(|c| c.id == "edit:copy-link").unwrap();
    assert_eq!(info.title, "Copy Link to This Page");
    assert_eq!(info.shortcut.as_deref(), Some("⌥⌘C"));
}

#[test]
fn title_is_the_commands_title_and_none_for_an_unknown_id() {
    assert_eq!(
        title("palette:open").map(|t| t.en),
        Some("Command Palette…")
    );
    assert!(title("no.such.command").is_none());
}

#[test]
fn list_has_one_entry_per_command_with_its_shortcut_label() {
    let listed = listed_in(Language::En);
    assert_eq!(listed.len(), registrations().len());
    for (info, (id, command)) in listed.iter().zip(bus().infos()) {
        assert_eq!(info.id, id);
        assert_eq!(info.title, command.title.en);
        assert_eq!(info.shortcut, defaults().of(id).map(binding_label), "{id}");
        assert_eq!(info.binding, info.default_binding, "{id}");
    }
    let palette = listed.iter().find(|c| c.id == "palette:open").unwrap();
    assert_eq!(palette.shortcut.as_deref(), Some("⌘K"));
}

#[test]
fn undo_and_redo_are_listed_with_their_shortcuts() {
    let listed = listed_in(Language::En);
    let shortcut = |id: &str| {
        listed
            .iter()
            .find(|c| c.id == id)
            .map(|c| (c.title.as_str(), c.shortcut.as_deref()))
    };
    assert_eq!(shortcut("edit:undo"), Some(("Undo", Some("⌘Z"))));
    assert_eq!(shortcut("edit:redo"), Some(("Redo", Some("⇧⌘Z"))));
}

#[test]
fn import_statement_is_listed_with_its_shortcut() {
    let listed = listed_in(Language::En);
    let import = listed.iter().find(|c| c.id == "statement:import").unwrap();
    assert_eq!(import.title, "Import Statement…");
    assert_eq!(import.shortcut.as_deref(), Some("⌘I"));
}

#[test]
fn add_invoice_is_listed_with_its_shortcut() {
    let listed = listed_in(Language::En);
    let add = listed.iter().find(|c| c.id == "document:add").unwrap();
    assert_eq!(add.title, "Add Invoice…");
    assert_eq!(add.shortcut.as_deref(), Some("⌘O"));
}

#[test]
fn the_documents_pages_and_adders_are_titled_in_both_languages() {
    for (id, english, german, shortcut) in [
        ("go:statements", "Accounts", "Konten", Some("⌘3")),
        ("go:documents", "Documents", "Dokumente", Some("⌘4")),
        (
            "document:add",
            "Add Invoice…",
            "Beleg hinzufügen …",
            Some("⌘O"),
        ),
        (
            "payslip:add",
            "Add Payslip…",
            "Lohnzettel hinzufügen …",
            None,
        ),
        (
            "other:add",
            "Add Other Document…",
            "Anderes Dokument hinzufügen …",
            None,
        ),
    ] {
        for (language, expected) in [(Language::En, english), (Language::De, german)] {
            let listed = listed_in(language);
            let command = listed.iter().find(|c| c.id == id).unwrap();

            assert_eq!(command.title, expected, "{id} {language:?}");
            assert_eq!(command.shortcut.as_deref(), shortcut, "{id}");
        }
    }
}

#[test]
fn the_tax_year_pages_are_titled_in_both_languages_with_shortcuts_5_to_9() {
    for (id, english, german, shortcut) in [
        (
            "go:year:newest",
            "Newest Tax Year",
            "Neuestes Steuerjahr",
            "⌘5",
        ),
        (
            "go:year:second",
            "Second Newest Tax Year",
            "Zweitneuestes Steuerjahr",
            "⌘6",
        ),
        (
            "go:year:third",
            "Third Newest Tax Year",
            "Drittneuestes Steuerjahr",
            "⌘7",
        ),
        (
            "go:year:fourth",
            "Fourth Newest Tax Year",
            "Viertneuestes Steuerjahr",
            "⌘8",
        ),
        (
            "go:year:fifth",
            "Fifth Newest Tax Year",
            "Fünftneuestes Steuerjahr",
            "⌘9",
        ),
    ] {
        for (language, expected) in [(Language::En, english), (Language::De, german)] {
            let listed = listed_in(language);
            let command = listed.iter().find(|c| c.id == id).unwrap();

            assert_eq!(command.title, expected, "{id} {language:?}");
            assert_eq!(command.shortcut.as_deref(), Some(shortcut), "{id}");
        }
    }
}

#[test]
fn review_lines_is_a_page_command_without_a_shortcut() {
    let listed = listed_in(Language::En);
    let review = listed.iter().find(|c| c.id == "go:review").unwrap();
    assert_eq!(review.title, "Review Lines");
    assert_eq!(review.shortcut, None);
}

#[test]
fn the_tax_year_commands_are_listed_with_titles_in_both_languages() {
    for (id, english, german, shortcut) in [
        (
            "year:export",
            "Export Tax Year…",
            "Steuerjahr exportieren …",
            Some("⌘E"),
        ),
        (
            "year:categories",
            "Choose Categories…",
            "Kategorien wählen …",
            None,
        ),
        ("year:ruleset", "Tax Rules…", "Steuerregeln …", None),
        (
            "year:log",
            "Show Tax Year Log",
            "Protokoll des Steuerjahrs anzeigen",
            None,
        ),
        (
            "year:archive",
            "Show Tax Year Archive",
            "Archiv des Steuerjahrs anzeigen",
            None,
        ),
        (
            "year:snapshot",
            "Open Snapshot PDF",
            "Schnappschuss-PDF öffnen",
            None,
        ),
        (
            "year:close",
            "Close Tax Year…",
            "Steuerjahr abschließen …",
            None,
        ),
        (
            "year:reopen",
            "Reopen Tax Year…",
            "Steuerjahr wieder öffnen …",
            None,
        ),
    ] {
        for (language, expected) in [(Language::En, english), (Language::De, german)] {
            let listed = listed_in(language);
            let command = listed.iter().find(|c| c.id == id).unwrap();

            assert_eq!(command.title, expected, "{id} {language:?}");
            assert_eq!(command.shortcut.as_deref(), shortcut, "{id}");
        }
    }
}

#[test]
fn export_tax_year_is_the_only_command_on_command_e() {
    let owners: Vec<&str> = ids()
        .into_iter()
        .filter(|id| defaults().of(id) == Some("Mod+E"))
        .collect();
    assert_eq!(owners, ["year:export"]);
}

#[test]
fn the_folder_commands_are_listed_without_a_shortcut() {
    let listed = listed_in(Language::En);
    for (id, title) in [
        ("app:logs", "Open Log Folder"),
        ("app:usage-log", "Show Usage Log"),
        ("app:data", "Show Data Folder"),
    ] {
        let command = listed.iter().find(|c| c.id == id).unwrap();
        assert_eq!(command.title, title, "{id}");
        assert_eq!(command.shortcut, None, "{id}");
    }
}

#[test]
fn the_usage_log_command_is_titled_in_german_too() {
    let listed = listed_in(Language::De);
    let command = listed.iter().find(|c| c.id == "app:usage-log").unwrap();
    assert_eq!(command.title, "Nutzungsprotokoll anzeigen");
}

#[test]
fn every_command_id_is_lower_case_words_joined_by_colons() {
    let word = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase() || c == '-');
    for id in ids() {
        let (head, rest) = id.split_once(':').unwrap_or((id, ""));
        assert!(
            word(head) && head.chars().all(|c| c != '-') && rest.split(':').all(word),
            "{id}"
        );
    }
}

#[test]
fn command_info_serializes_with_a_null_shortcut_when_there_is_none() {
    let info = CommandInfo {
        id: "x".into(),
        title: "X".into(),
        shortcut: None,
        binding: None,
        default_binding: Some("Mod+1".into()),
    };
    assert_eq!(
        serde_json::to_value(&info).unwrap(),
        serde_json::json!({
            "id": "x",
            "title": "X",
            "shortcut": null,
            "binding": null,
            "defaultBinding": "Mod+1"
        })
    );
}
