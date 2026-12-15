use std::collections::HashSet;

use burrow_tauri::menu::{Entry, Item, MenuSpec, Native};

use super::{default_keys, menus};
use crate::commands;
use crate::i18n::with_lang;
use crate::settings::Language;

fn menu(title: &str) -> MenuSpec {
    with_lang(Language::En, menus)
        .into_iter()
        .find(|menu| menu.title == title)
        .unwrap()
}

/// The menu's command ids, in groups split at the separators.
fn groups(title: &str) -> Vec<Vec<String>> {
    let mut groups = vec![Vec::new()];
    for entry in menu(title).entries {
        match entry {
            Entry::Item(item) => groups.last_mut().unwrap().push(item.command),
            Entry::Separator => groups.push(Vec::new()),
            _ => {}
        }
    }
    groups.retain(|group| !group.is_empty());
    groups
}

fn menu_ids() -> Vec<String> {
    menus()
        .into_iter()
        .flat_map(|menu| menu.entries)
        .filter_map(|entry| match entry {
            Entry::Item(item) => Some(item.command),
            _ => None,
        })
        .collect()
}

#[test]
fn every_menu_item_names_a_known_command() {
    for id in menu_ids() {
        assert!(commands::bus().knows(&id), "{id}");
    }
}

#[test]
fn no_command_appears_twice_across_the_menus() {
    let ids = menu_ids();
    let unique: HashSet<&String> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len(), "{ids:?}");
}

#[test]
fn menu_titles_follow_the_language() {
    let titles = |language| -> Vec<String> {
        with_lang(language, menus)
            .into_iter()
            .map(|menu| menu.title)
            .collect()
    };
    let name = crate::APP_NAME;
    assert_eq!(
        titles(Language::En),
        [
            name, "File", "Edit", "View", "Go", "Tax Year", "Window", "Help"
        ]
    );
    assert_eq!(
        titles(Language::De),
        [
            name,
            "Ablage",
            "Bearbeiten",
            "Darstellung",
            "Gehe zu",
            "Steuerjahr",
            "Fenster",
            "Hilfe"
        ]
    );
}

#[test]
fn the_go_menu_groups_the_palette_the_pages_the_tax_years_and_the_history() {
    assert_eq!(
        groups("Go"),
        [
            vec!["palette:open"],
            vec![
                "go:today",
                "go:subscriptions",
                "go:statements",
                "go:documents",
                "go:review"
            ],
            vec![
                "go:year:newest",
                "go:year:second",
                "go:year:third",
                "go:year:fourth",
                "go:year:fifth"
            ],
            vec!["go:back", "go:forward"],
        ]
    );
}

#[test]
fn the_tax_year_menu_groups_export_setup_records_and_closing() {
    assert_eq!(
        groups("Tax Year"),
        [
            vec!["year:export"],
            vec!["year:categories", "year:ruleset"],
            vec!["view:payslips", "year:log", "year:archive", "year:snapshot"],
            vec!["year:close", "year:reopen"],
        ]
    );
}

#[test]
fn every_year_command_is_in_the_tax_year_menu() {
    let in_menu: HashSet<String> = groups("Tax Year")
        .into_iter()
        .flatten()
        .filter(|id| id.starts_with("year:"))
        .collect();
    let year_commands: HashSet<String> = commands::bus()
        .infos()
        .map(|(id, _)| id.to_string())
        .filter(|id| id.starts_with("year:"))
        .collect();
    assert_eq!(in_menu, year_commands);
}

#[test]
fn the_file_menu_lists_the_importers_and_adders_in_order() {
    assert_eq!(
        groups("File"),
        [vec![
            "statement:import",
            "document:add",
            "payslip:add",
            "other:add",
            "subscription:new"
        ]]
    );
}

#[test]
fn the_help_menu_offers_the_log_and_data_folders() {
    assert_eq!(
        groups("Help"),
        [vec!["app:logs", "app:usage-log", "app:data"]]
    );
}

fn items(language: Language) -> Vec<Item> {
    with_lang(language, menus)
        .into_iter()
        .flat_map(|menu| menu.entries)
        .filter_map(|entry| match entry {
            Entry::Item(item) => Some(item),
            _ => None,
        })
        .collect()
}

fn natives(language: Language) -> Vec<(Native, Option<String>)> {
    with_lang(language, menus)
        .into_iter()
        .flat_map(|menu| menu.entries)
        .filter_map(|entry| match entry {
            Entry::Native(native, text) => Some((native, text)),
            _ => None,
        })
        .collect()
}

/// A menu's entries in groups split at the separators; items by command id, native items by variant name.
fn layout(title: &str) -> Vec<Vec<String>> {
    let mut groups = vec![Vec::new()];
    for entry in menu(title).entries {
        match entry {
            Entry::Item(item) => groups.last_mut().unwrap().push(item.command),
            Entry::Native(native, _) => groups.last_mut().unwrap().push(format!("{native:?}")),
            Entry::Separator => groups.push(Vec::new()),
            _ => {}
        }
    }
    groups
}

#[test]
fn the_default_keys_are_the_menu_items_keys() {
    let defaults = default_keys();
    for item in items(Language::En) {
        assert_eq!(
            defaults.of(&item.command),
            item.key.as_deref(),
            "{}",
            item.command
        );
    }
}

#[test]
fn every_command_has_a_default_key_entry() {
    let defaults = default_keys();
    for (id, _) in commands::bus().infos() {
        assert!(defaults.knows(id), "{id}");
    }
}

#[test]
fn punctuation_keys_are_kept_in_stored_form() {
    let defaults = default_keys();
    for (command, key) in [
        ("go:back", "Mod+["),
        ("go:forward", "Mod+]"),
        ("app:settings", "Mod+,"),
    ] {
        assert_eq!(defaults.of(command), Some(key), "{command}");
    }
}

#[test]
fn commands_without_a_default_key_are_known_but_unbound() {
    let defaults = default_keys();
    assert!(defaults.knows("go:review"));
    assert_eq!(defaults.of("go:review"), None);
}

#[test]
fn macos_items_carry_the_apps_text_in_both_languages() {
    let name = crate::APP_NAME;
    let texts = |language| -> Vec<(Native, String)> {
        natives(language)
            .into_iter()
            .map(|(native, text)| (native, text.expect("every native item carries text")))
            .collect()
    };
    assert_eq!(
        texts(Language::En),
        [
            (Native::About, format!("About {name}")),
            (Native::Services, "Services".to_string()),
            (Native::Hide, format!("Hide {name}")),
            (Native::HideOthers, "Hide Others".to_string()),
            (Native::ShowAll, "Show All".to_string()),
            (Native::Quit, format!("Quit {name}")),
            (Native::CloseWindow, "Close Window".to_string()),
            (Native::Cut, "Cut".to_string()),
            (Native::Copy, "Copy".to_string()),
            (Native::Paste, "Paste".to_string()),
            (Native::SelectAll, "Select All".to_string()),
            (Native::Fullscreen, "Enter Full Screen".to_string()),
            (Native::Minimize, "Minimize".to_string()),
            (Native::Maximize, "Zoom".to_string()),
            (Native::BringAllToFront, "Bring All to Front".to_string()),
        ]
    );
    assert_eq!(
        texts(Language::De),
        [
            (Native::About, format!("Über {name}")),
            (Native::Services, "Dienste".to_string()),
            (Native::Hide, format!("{name} ausblenden")),
            (Native::HideOthers, "Andere ausblenden".to_string()),
            (Native::ShowAll, "Alle einblenden".to_string()),
            (Native::Quit, format!("{name} beenden")),
            (Native::CloseWindow, "Fenster schließen".to_string()),
            (Native::Cut, "Ausschneiden".to_string()),
            (Native::Copy, "Kopieren".to_string()),
            (Native::Paste, "Einsetzen".to_string()),
            (Native::SelectAll, "Alles auswählen".to_string()),
            (Native::Fullscreen, "Vollbildmodus aktivieren".to_string()),
            (Native::Minimize, "Im Dock ablegen".to_string()),
            (Native::Maximize, "Zoomen".to_string()),
            (
                Native::BringAllToFront,
                "Alle nach vorne bringen".to_string()
            ),
        ]
    );
}

#[test]
fn command_item_labels_follow_the_language() {
    let label = |language, command: &str| {
        items(language)
            .into_iter()
            .find(|item| item.command == command)
            .unwrap()
            .label
    };
    assert_eq!(label(Language::En, "edit:undo"), "Undo");
    assert_eq!(label(Language::De, "edit:undo"), "Widerrufen");
    assert_eq!(label(Language::En, "go:today"), "Today");
    assert_eq!(label(Language::De, "go:today"), "Heute");
}

#[test]
fn the_app_menu_groups_about_settings_services_hiding_and_quit() {
    assert_eq!(
        layout(crate::APP_NAME),
        [
            vec!["About"],
            vec!["app:settings"],
            vec!["Services"],
            vec!["Hide", "HideOthers", "ShowAll"],
            vec!["Quit"],
        ]
    );
    let settings = items(Language::En)
        .into_iter()
        .find(|item| item.command == "app:settings")
        .unwrap();
    assert_eq!(settings.key.as_deref(), Some("Mod+,"));
}

#[test]
fn the_edit_menu_groups_history_text_editing_the_filter_and_the_page_link() {
    assert_eq!(
        layout("Edit"),
        [
            vec!["edit:undo", "edit:redo"],
            vec!["Cut", "Copy", "Paste", "SelectAll"],
            vec!["filter:focus"],
            vec!["edit:copy-link"],
        ]
    );
}

#[test]
fn the_view_menu_holds_only_the_windows_full_screen_item() {
    assert_eq!(layout("View"), [vec!["Fullscreen"]]);
}

#[test]
fn the_window_menu_groups_minimize_and_zoom_apart_from_bring_all_to_front() {
    assert_eq!(
        layout("Window"),
        [vec!["Minimize", "Maximize"], vec!["BringAllToFront"]]
    );
}
