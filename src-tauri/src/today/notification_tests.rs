use super::*;
use crate::i18n::with_lang;
use crate::notify::Permission;
use crate::settings::Language;

fn step(key: &str) -> Step {
    Step {
        key: key.into(),
        title: format!("{key} title"),
        detail: format!("{key} detail"),
        line: format!("{key} line"),
        button: format!("{key} button"),
        target: StepTarget::Review,
    }
}

fn view(next: Option<Step>, also: Vec<Step>) -> TodayView {
    TodayView {
        date: "Friday, 13 November".into(),
        next,
        also,
        upcoming: vec![],
        year: None,
        statements: vec![],
    }
}

fn keys(steps: &[Step]) -> Vec<&str> {
    steps.iter().map(|s| s.key.as_str()).collect()
}

#[test]
fn persistent_or_unknown_notifications_add_no_step() {
    for permission in [Permission::Persistent, Permission::Unknown] {
        assert_eq!(notifications_step(permission), None, "{permission:?}");
    }
}

#[test]
fn notifications_that_need_fixing_add_a_step_with_the_matching_texts() {
    for (permission, title, button) in [
        (
            Permission::Temporary,
            "Make Hamster’s notifications persistent",
            "Open System Settings",
        ),
        (
            Permission::Off,
            "Allow Hamster’s notifications",
            "Open System Settings",
        ),
        (
            Permission::NotAsked,
            "Allow Hamster’s notifications",
            "Allow Notifications",
        ),
    ] {
        let step = with_lang(Language::En, || notifications_step(permission))
            .unwrap_or_else(|| panic!("{permission:?} adds a step"));
        assert_eq!(step.key, "notifications", "{permission:?}");
        assert_eq!(step.title, title, "{permission:?}");
        assert_eq!(step.button, button, "{permission:?}");
        assert_eq!(step.target, StepTarget::Notifications, "{permission:?}");
    }
}

#[test]
fn the_notifications_step_reads_in_german() {
    for (permission, title, button) in [
        (
            Permission::Temporary,
            "Stelle Hamsters Mitteilungen auf dauerhaft",
            "Systemeinstellungen öffnen",
        ),
        (
            Permission::Off,
            "Erlaube Hamsters Mitteilungen",
            "Systemeinstellungen öffnen",
        ),
        (
            Permission::NotAsked,
            "Erlaube Hamsters Mitteilungen",
            "Mitteilungen erlauben",
        ),
    ] {
        let step = with_lang(Language::De, || notifications_step(permission))
            .unwrap_or_else(|| panic!("{permission:?} adds a step"));
        assert_eq!(step.title, title, "{permission:?}");
        assert_eq!(step.button, button, "{permission:?}");
    }
}

#[test]
fn putting_a_step_first_demotes_the_headline_to_the_first_quiet_row() {
    let mut today = view(Some(step("review")), vec![step("attach"), step("draft")]);
    today.put_first(step("notifications"));
    assert_eq!(today.next, Some(step("notifications")));
    assert_eq!(keys(&today.also), ["review", "attach", "draft"]);
}

#[test]
fn putting_a_step_first_without_a_headline_leaves_the_quiet_rows_alone() {
    let mut today = view(None, vec![step("attach")]);
    today.put_first(step("notifications"));
    assert_eq!(today.next, Some(step("notifications")));
    assert_eq!(keys(&today.also), ["attach"]);
}
