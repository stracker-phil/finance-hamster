use std::collections::HashSet;

use super::{FILE, HELP, MENUS};
use crate::commands;

fn menu_ids() -> Vec<&'static str> {
    MENUS
        .iter()
        .flat_map(|(_, groups)| groups.iter().flat_map(|group| group.iter().copied()))
        .chain(FILE.iter().flat_map(|group| group.iter().copied()))
        .chain(HELP.iter().flat_map(|group| group.iter().copied()))
        .collect()
}

#[test]
fn every_menu_item_names_a_known_command() {
    for id in menu_ids() {
        assert!(commands::find(id).is_some(), "{id}");
    }
}

#[test]
fn no_command_appears_twice_across_the_menus() {
    let ids = menu_ids();
    let unique: HashSet<&str> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len(), "{ids:?}");
}

#[test]
fn every_menu_title_has_an_english_and_a_german_text() {
    for (title, _) in MENUS {
        assert!(!title.en.is_empty(), "{title:?}");
        assert!(!title.de.is_empty(), "{title:?}");
    }
    let titles: Vec<(&str, &str)> = MENUS.iter().map(|(t, _)| (t.en, t.de)).collect();
    assert!(titles.contains(&("View", "Darstellung")), "{titles:?}");
    assert!(titles.contains(&("Go", "Gehe zu")), "{titles:?}");
}

#[test]
fn the_go_menu_groups_the_pages_the_tax_years_and_the_history() {
    let (_, groups) = MENUS.iter().find(|(title, _)| title.en == "Go").unwrap();
    assert_eq!(
        *groups,
        &[
            &[
                "go:today",
                "go:subscriptions",
                "go:statements",
                "go:documents",
                "go:review"
            ][..],
            &[
                "go:year:newest",
                "go:year:second",
                "go:year:third",
                "go:year:fourth",
                "go:year:fifth"
            ][..],
            &["go:back", "go:forward"][..],
        ][..]
    );
}

#[test]
fn the_tax_year_menu_groups_export_setup_records_and_closing() {
    let (title, groups) = MENUS
        .iter()
        .find(|(title, _)| title.en == "Tax Year")
        .unwrap();
    assert_eq!(title.de, "Steuerjahr");
    assert_eq!(
        *groups,
        &[
            &["year:export"][..],
            &["year:categories", "year:ruleset"][..],
            &["year:log", "year:archive", "year:snapshot"][..],
            &["year:close", "year:reopen"][..],
        ][..]
    );
}

#[test]
fn every_year_command_is_in_the_tax_year_menu() {
    let (_, groups) = MENUS
        .iter()
        .find(|(title, _)| title.en == "Tax Year")
        .unwrap();
    let in_menu: HashSet<&str> = groups.iter().flat_map(|g| g.iter().copied()).collect();
    let year_commands: HashSet<&str> = commands::COMMANDS
        .iter()
        .map(|c| c.id)
        .filter(|id| id.starts_with("year:"))
        .collect();
    assert_eq!(in_menu, year_commands);
}

#[test]
fn the_file_menu_lists_the_importers_and_adders_in_order() {
    assert_eq!(
        FILE,
        &[&[
            "statement:import",
            "document:add",
            "payslip:add",
            "other:add",
            "subscription:new"
        ][..]]
    );
}

#[test]
fn the_help_menu_offers_the_log_and_data_folders() {
    assert_eq!(HELP, &[&["app:logs", "app:data"][..]]);
}
