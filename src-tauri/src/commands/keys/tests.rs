use super::*;
use crate::test_support::temp_config_dir;
use burrow_core::keys::KeyOverrides;
use serde_json::{Value, json};

fn keys(dir: &Path) -> Keybindings {
    Keybindings::open(dir)
}

fn edit_with(keys: &Keybindings, page_json: Value) -> AppResult<()> {
    let edit: ShortcutEdit = serde_json::from_value(page_json).unwrap();
    keys.edit(&edit)
}

fn set_with(keys: &Keybindings, id: &str, binding: Option<&str>) -> AppResult<()> {
    edit_with(
        keys,
        match binding {
            Some(binding) => {
                json!({ "action": "set", "command": id, "binding": binding, "takenFrom": [] })
            }
            None => json!({ "action": "clear", "command": id }),
        },
    )
}

fn reassign_with(keys: &Keybindings, id: &str, binding: &str, from: &[&str]) -> AppResult<()> {
    edit_with(
        keys,
        json!({ "action": "set", "command": id, "binding": binding, "takenFrom": from }),
    )
}

fn reset_with(keys: &Keybindings, id: &str, from: &[&str]) -> AppResult<()> {
    edit_with(
        keys,
        json!({ "action": "reset", "command": id, "takenFrom": from }),
    )
}

fn set(dir: &Path, id: &str, binding: Option<&str>) -> AppResult<()> {
    set_with(&keys(dir), id, binding)
}

fn reassign(dir: &Path, id: &str, binding: &str) -> AppResult<()> {
    reassign_with(&keys(dir), id, binding, &["other"])
}

fn reset(dir: &Path, id: &str) -> AppResult<()> {
    reset_with(&keys(dir), id, &[])
}

fn load(dir: &Path) -> KeyOverrides {
    KeybindingsStore::open(dir.join(FILE_NAME), RENAMED).overrides()
}

fn file_of(dir: &Path) -> Value {
    let text = std::fs::read_to_string(dir.join(FILE_NAME)).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn shortcut(dir: &Path, id: &str) -> Option<String> {
    keys(dir).effective(id)
}

fn refusal(result: AppResult<()>) -> String {
    match result {
        Err(AppError::InvalidInput(message)) => message,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn without_a_file_every_command_keeps_its_default() {
    let dir = temp_config_dir();
    assert!(load(dir.path()).is_empty());
    for (id, _) in crate::commands::bus().infos() {
        assert_eq!(
            shortcut(dir.path(), id).as_deref(),
            defaults().of(id),
            "{id}"
        );
    }
}

#[test]
fn overrides_hold_the_set_keys_and_the_cleared_ones_as_null() {
    let dir = temp_config_dir();
    let keys = keys(dir.path());
    assert!(keys.overrides().is_empty());

    set_with(&keys, "go:today", Some("CmdOrCtrl+Alt+T")).unwrap();
    set_with(&keys, "edit:undo", None).unwrap();

    assert_eq!(
        serde_json::to_value(keys.overrides()).unwrap(),
        json!({ "go:today": "Mod+Alt+T", "edit:undo": null })
    );
}

fn corrupt_copies(dir: &Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            let name = p.file_name().unwrap().to_string_lossy();
            name.starts_with("keybindings.json.") && name.ends_with(".corrupt")
        })
        .collect()
}

fn write_file(dir: &Path, value: Value) {
    std::fs::write(dir.join(FILE_NAME), value.to_string()).unwrap();
}

#[test]
fn an_unreadable_file_counts_as_no_overrides_and_is_moved_aside() {
    let dir = temp_config_dir();
    std::fs::write(dir.path().join(FILE_NAME), "{ not json").unwrap();

    assert!(load(dir.path()).is_empty());

    assert!(!dir.path().join(FILE_NAME).exists());
    let kept = corrupt_copies(dir.path());
    assert_eq!(kept.len(), 1);
    assert_eq!(std::fs::read_to_string(&kept[0]).unwrap(), "{ not json");
}

#[test]
fn opening_reports_a_broken_file_and_applies_the_defaults() {
    let dir = temp_config_dir();
    std::fs::write(dir.path().join(FILE_NAME), "{ not json").unwrap();

    let keys = keys(dir.path());

    assert!(keys.moved_aside());
    assert!(keys.overrides().is_empty());
    assert_eq!(
        keys.effective("go:today").as_deref(),
        defaults().of("go:today")
    );
}

#[test]
fn opening_reports_nothing_for_a_good_or_missing_file() {
    let missing = temp_config_dir();
    assert!(!keys(missing.path()).moved_aside());

    let good = temp_config_dir();
    write_file(good.path(), json!({ "go:today": "CmdOrCtrl+Alt+T" }));
    assert!(!keys(good.path()).moved_aside());
}

#[test]
fn changing_a_shortcut_works_after_an_unreadable_file_was_moved_aside() {
    let dir = temp_config_dir();
    std::fs::write(dir.path().join(FILE_NAME), "{ not json").unwrap();

    set(dir.path(), "go:today", Some("CmdOrCtrl+Alt+T")).unwrap();

    assert_eq!(file_of(dir.path()), json!({ "go:today": "Mod+Alt+T" }));
    let kept = corrupt_copies(dir.path());
    assert_eq!(kept.len(), 1);
    assert_eq!(std::fs::read_to_string(&kept[0]).unwrap(), "{ not json");
}

#[test]
fn shortcuts_saved_under_the_old_dotted_ids_carry_over_to_the_colon_ids() {
    let dir = temp_config_dir();
    write_file(
        dir.path(),
        json!({ "go.today": "CmdOrCtrl+Alt+T", "settings.open": null, "go.review": "CmdOrCtrl+Shift+R" }),
    );

    let overrides = load(dir.path());

    assert_eq!(
        serde_json::to_value(&overrides).unwrap(),
        json!({ "go:today": "Mod+Alt+T", "app:settings": null, "go:review": "Mod+Shift+R" })
    );
    assert_eq!(
        shortcut(dir.path(), "go:today").as_deref(),
        Some("Mod+Alt+T")
    );
    assert_eq!(shortcut(dir.path(), "app:settings"), None);
}

#[test]
fn an_entry_under_the_new_id_wins_over_one_under_the_old_id() {
    let dir = temp_config_dir();
    write_file(
        dir.path(),
        json!({ "go.today": "CmdOrCtrl+Alt+T", "go:today": "CmdOrCtrl+Alt+Y" }),
    );

    assert_eq!(
        serde_json::to_value(load(dir.path())).unwrap(),
        json!({ "go:today": "Mod+Alt+Y" })
    );
}

#[test]
fn the_next_save_writes_carried_over_entries_under_their_new_ids() {
    let dir = temp_config_dir();
    write_file(dir.path(), json!({ "go.today": "CmdOrCtrl+Alt+T" }));

    set(dir.path(), "go:review", Some("CmdOrCtrl+Shift+R")).unwrap();

    assert_eq!(
        file_of(dir.path()),
        json!({ "go:today": "Mod+Alt+T", "go:review": "Mod+Shift+R" })
    );
}

#[test]
fn every_old_id_leads_to_a_command_and_none_is_still_a_command() {
    let bus = crate::commands::bus();
    for (old, new) in RENAMED {
        assert!(bus.knows(new), "{new}");
        assert!(!bus.knows(old), "{old}");
    }
}

#[test]
fn reassigning_a_taken_shortcut_moves_it_in_one_save() {
    let dir = temp_config_dir();

    reassign(dir.path(), "go:review", "CmdOrCtrl+K").unwrap();

    assert_eq!(
        file_of(dir.path()),
        json!({ "palette:open": null, "go:review": "Mod+K" })
    );
    assert_eq!(shortcut(dir.path(), "go:review").as_deref(), Some("Mod+K"));
    assert_eq!(shortcut(dir.path(), "palette:open"), None);
}

#[test]
fn reassigning_matches_the_holder_whatever_the_order_or_case_of_the_keys() {
    let dir = temp_config_dir();

    reassign(dir.path(), "go:review", "Shift+CmdOrCtrl+z").unwrap();

    assert_eq!(shortcut(dir.path(), "edit:redo"), None);
    assert_eq!(
        shortcut(dir.path(), "go:review").as_deref(),
        Some("Mod+Shift+Z")
    );
}

#[test]
fn reassigning_a_free_shortcut_just_sets_it() {
    let dir = temp_config_dir();

    reassign(dir.path(), "go:review", "CmdOrCtrl+Alt+Q").unwrap();

    assert_eq!(file_of(dir.path()), json!({ "go:review": "Mod+Alt+Q" }));
}

#[test]
fn reassigning_an_invalid_shortcut_is_refused_and_changes_nothing() {
    let dir = temp_config_dir();

    assert_eq!(
        refusal(reassign(dir.path(), "go:review", "Shift+K")),
        "⇧K needs ⌘, ⌃ or ⌥ and one key"
    );

    assert!(load(dir.path()).is_empty());
    assert!(!dir.path().join(FILE_NAME).exists());
}

#[test]
fn reassigning_an_unknown_command_is_not_found() {
    let dir = temp_config_dir();
    assert!(matches!(
        reassign(dir.path(), "no.such.command", "CmdOrCtrl+Alt+Q"),
        Err(AppError::NotFound(_))
    ));
}

#[test]
fn a_new_shortcut_is_stored_and_replaces_the_default() {
    let dir = temp_config_dir();
    set(dir.path(), "go:today", Some("CmdOrCtrl+Alt+T")).unwrap();
    assert_eq!(file_of(dir.path()), json!({ "go:today": "Mod+Alt+T" }));
    assert_eq!(
        shortcut(dir.path(), "go:today").as_deref(),
        Some("Mod+Alt+T")
    );
    assert_eq!(
        shortcut(dir.path(), "go:subscriptions").as_deref(),
        Some("Mod+2")
    );
}

#[test]
fn a_command_can_be_given_a_shortcut_it_never_had() {
    let dir = temp_config_dir();
    set(dir.path(), "go:review", Some("CmdOrCtrl+Shift+R")).unwrap();
    assert_eq!(
        shortcut(dir.path(), "go:review").as_deref(),
        Some("Mod+Shift+R")
    );
}

#[test]
fn no_shortcut_is_stored_as_null_and_removes_the_default() {
    let dir = temp_config_dir();
    set(dir.path(), "edit:undo", None).unwrap();
    assert_eq!(file_of(dir.path()), json!({ "edit:undo": null }));
    assert_eq!(shortcut(dir.path(), "edit:undo"), None);
}

#[test]
fn setting_the_default_again_removes_the_override() {
    let dir = temp_config_dir();
    set(dir.path(), "go:today", Some("CmdOrCtrl+Alt+T")).unwrap();
    set(dir.path(), "go:today", Some("CmdOrCtrl+1")).unwrap();
    assert_eq!(file_of(dir.path()), json!({}));
}

#[test]
fn reset_brings_back_the_default_or_no_shortcut() {
    let dir = temp_config_dir();
    set(dir.path(), "go:today", Some("CmdOrCtrl+Alt+T")).unwrap();
    set(dir.path(), "go:review", Some("CmdOrCtrl+Shift+R")).unwrap();
    reset(dir.path(), "go:today").unwrap();
    reset(dir.path(), "go:review").unwrap();
    assert_eq!(file_of(dir.path()), json!({}));
    assert_eq!(shortcut(dir.path(), "go:today").as_deref(), Some("Mod+1"));
    assert_eq!(shortcut(dir.path(), "go:review"), None);
}

#[test]
fn a_shortcut_needs_a_modifier_other_than_shift() {
    let dir = temp_config_dir();
    for (accelerator, label) in [("K", "K"), ("Shift+K", "⇧K")] {
        assert_eq!(
            refusal(set(dir.path(), "go:review", Some(accelerator))),
            format!("{label} needs ⌘, ⌃ or ⌥ and one key"),
            "{accelerator:?}"
        );
    }
    assert!(load(dir.path()).is_empty());
}

#[test]
fn keys_a_menu_cannot_show_are_refused_in_both_languages_and_nothing_is_saved() {
    use crate::i18n::with_lang;
    use crate::settings::Language;
    let dir = temp_config_dir();
    for (accelerator, label) in [
        ("Alt+R", "⌥R"),
        ("Alt+Shift+K", "⌥⇧K"),
        ("CmdOrCtrl+Ü", "⌘Ü"),
    ] {
        for (language, message) in [
            (
                Language::En,
                format!(
                    "{label} can't go on a menu item: it needs ⌘ or ⌃ and a key the menu can show"
                ),
            ),
            (
                Language::De,
                format!(
                    "{label} passt nicht in ein Menü: Es braucht ⌘ oder ⌃ und eine Taste, die das Menü zeigen kann"
                ),
            ),
        ] {
            let result = with_lang(language, || set(dir.path(), "go:review", Some(accelerator)));
            assert_eq!(refusal(result), message, "{accelerator} {language:?}");
        }
    }
    assert!(load(dir.path()).is_empty());
    assert!(!dir.path().join(FILE_NAME).exists());
}

#[test]
fn an_old_file_in_cmd_or_ctrl_spelling_loads_and_the_first_edit_rewrites_every_entry() {
    let dir = temp_config_dir();
    write_file(
        dir.path(),
        json!({ "go:today": "CmdOrCtrl+Alt+T", "edit:undo": null, "go:back": "CmdOrCtrl+Shift+B" }),
    );

    assert_eq!(
        shortcut(dir.path(), "go:today").as_deref(),
        Some("Mod+Alt+T")
    );
    assert_eq!(shortcut(dir.path(), "edit:undo"), None);

    set(dir.path(), "go:review", Some("CmdOrCtrl+Shift+R")).unwrap();

    assert_eq!(
        file_of(dir.path()),
        json!({
            "go:today": "Mod+Alt+T",
            "edit:undo": null,
            "go:back": "Mod+Shift+B",
            "go:review": "Mod+Shift+R"
        })
    );
}

fn listed(keys: &Keybindings, id: &str) -> crate::commands::CommandInfo {
    crate::commands::list_with(keys)
        .into_iter()
        .find(|c| c.id == id)
        .unwrap()
}

#[test]
fn the_list_shows_a_changed_binding_next_to_the_default_until_reset() {
    let dir = temp_config_dir();
    let keys = keys(dir.path());
    let fresh = listed(&keys, "go:today");
    assert_eq!(fresh.binding.as_deref(), Some("Mod+1"));
    assert_eq!(fresh.binding, fresh.default_binding);

    set_with(&keys, "go:today", Some("CmdOrCtrl+Alt+T")).unwrap();
    let changed = listed(&keys, "go:today");
    assert_eq!(changed.binding.as_deref(), Some("Mod+Alt+T"));
    assert_eq!(changed.default_binding.as_deref(), Some("Mod+1"));
    assert_eq!(changed.shortcut.as_deref(), Some("⌥⌘T"));

    reset_with(&keys, "go:today", &[]).unwrap();
    let back = listed(&keys, "go:today");
    assert_eq!(back.binding, back.default_binding);
}

#[test]
fn the_list_shows_no_binding_for_a_cleared_command_and_keeps_its_default() {
    let dir = temp_config_dir();
    let keys = keys(dir.path());
    set_with(&keys, "go:today", None).unwrap();

    let info = listed(&keys, "go:today");

    assert_eq!(info.binding, None);
    assert_eq!(info.shortcut, None);
    assert_eq!(info.default_binding.as_deref(), Some("Mod+1"));
}

#[test]
fn a_command_without_a_default_lists_no_default_binding() {
    let dir = temp_config_dir();
    let keys = keys(dir.path());
    set_with(&keys, "go:review", Some("CmdOrCtrl+Shift+R")).unwrap();

    let info = listed(&keys, "go:review");

    assert_eq!(info.binding.as_deref(), Some("Mod+Shift+R"));
    assert_eq!(info.default_binding, None);
}

#[test]
fn named_keys_are_drawn_as_their_symbol_in_the_list() {
    let dir = temp_config_dir();
    let keys = keys(dir.path());
    set_with(&keys, "go:review", Some("CmdOrCtrl+Enter")).unwrap();

    assert_eq!(listed(&keys, "go:review").shortcut.as_deref(), Some("⌘↩"));
}

#[test]
fn check_accepts_a_valid_shortcut_even_when_another_command_holds_it() {
    let dir = temp_config_dir();
    let keys = keys(dir.path());

    for binding in ["CmdOrCtrl+Alt+Q", "CmdOrCtrl+K", "Shift+CmdOrCtrl+Z"] {
        keys.check("go:review", binding)
            .unwrap_or_else(|e| panic!("{binding}: {e:?}"));
    }
    assert!(!dir.path().join(FILE_NAME).exists());
}

#[test]
fn check_refuses_a_shortcut_without_command_control_or_option() {
    let dir = temp_config_dir();
    for (binding, label) in [("K", "K"), ("Shift+K", "⇧K")] {
        assert_eq!(
            refusal(keys(dir.path()).check("go:review", binding)),
            format!("{label} needs ⌘, ⌃ or ⌥ and one key"),
            "{binding:?}"
        );
    }
}

#[test]
fn check_refuses_text_that_is_not_a_key_and_keys_a_menu_cannot_show() {
    let dir = temp_config_dir();
    assert_eq!(
        refusal(keys(dir.path()).check("go:review", "CmdOrCtrl+Shift")),
        "This is not a key"
    );
    for binding in ["Alt+R", "CmdOrCtrl+Ü"] {
        assert!(
            matches!(
                keys(dir.path()).check("go:review", binding),
                Err(AppError::InvalidInput(_))
            ),
            "{binding}"
        );
    }
}

#[test]
fn check_of_an_unknown_command_is_not_found() {
    let dir = temp_config_dir();
    assert!(matches!(
        keys(dir.path()).check("no.such.command", "CmdOrCtrl+Alt+Q"),
        Err(AppError::NotFound(_))
    ));
}

#[test]
fn unknown_and_dotted_ids_are_not_commands() {
    let bus = crate::commands::bus();
    for id in ["no.such.command", "go.today", "", "go:nowhere"] {
        assert!(!bus.knows(id), "{id:?}");
    }
}

#[test]
fn text_that_names_no_single_key_is_refused() {
    let dir = temp_config_dir();
    for accelerator in [
        "CmdOrCtrl",
        "CmdOrCtrl+Shift",
        "CmdOrCtrl+",
        "",
        "Hyper+K",
        "CmdOrCtrl+K+L",
    ] {
        assert_eq!(
            refusal(set(dir.path(), "go:review", Some(accelerator))),
            "This is not a key",
            "{accelerator:?}"
        );
    }
    assert!(load(dir.path()).is_empty());
}

#[test]
fn accepted_shortcuts_combine_modifiers_with_one_key_and_are_stored_in_burrows_form() {
    let dir = temp_config_dir();
    for (accelerator, stored) in [
        ("CmdOrCtrl+Shift+R", "Mod+Shift+R"),
        ("Ctrl+R", "Ctrl+R"),
        ("Ctrl+Alt+Shift+CmdOrCtrl+R", "Mod+Ctrl+Alt+Shift+R"),
        ("CmdOrCtrl+F5", "Mod+F5"),
        ("CmdOrCtrl+;", "Mod+;"),
    ] {
        set(dir.path(), "go:review", Some(accelerator)).unwrap_or_else(|e| {
            panic!("{accelerator}: {e:?}");
        });
        assert_eq!(shortcut(dir.path(), "go:review").as_deref(), Some(stored));
    }
}

#[test]
fn a_shortcut_another_command_uses_is_refused_whatever_the_order_or_case() {
    let dir = temp_config_dir();
    for (accelerator, message) in [
        ("CmdOrCtrl+K", "⌘K is already used by Command Palette…"),
        ("CmdOrCtrl+k", "⌘K is already used by Command Palette…"),
        ("Shift+CmdOrCtrl+Z", "⇧⌘Z is already used by Redo"),
    ] {
        assert_eq!(
            refusal(set(dir.path(), "go:review", Some(accelerator))),
            message,
            "{accelerator}"
        );
    }
    assert!(load(dir.path()).is_empty());
}

#[test]
fn a_shortcut_freed_by_another_override_can_be_taken() {
    let dir = temp_config_dir();
    set(dir.path(), "palette:open", None).unwrap();
    set(dir.path(), "go:review", Some("CmdOrCtrl+K")).unwrap();
    assert_eq!(
        file_of(dir.path()),
        json!({ "palette:open": null, "go:review": "Mod+K" })
    );
}

#[test]
fn a_default_an_override_moved_away_from_can_be_taken() {
    let dir = temp_config_dir();
    set(dir.path(), "go:today", Some("CmdOrCtrl+Alt+T")).unwrap();
    set(dir.path(), "go:review", Some("CmdOrCtrl+1")).unwrap();
    assert_eq!(shortcut(dir.path(), "go:review").as_deref(), Some("Mod+1"));
}

#[test]
fn a_command_may_keep_its_own_shortcut_when_set_again() {
    let dir = temp_config_dir();
    set(dir.path(), "go:review", Some("CmdOrCtrl+Shift+R")).unwrap();
    set(dir.path(), "go:review", Some("CmdOrCtrl+Shift+R")).unwrap();
    assert_eq!(file_of(dir.path()), json!({ "go:review": "Mod+Shift+R" }));
}

#[test]
fn reset_is_refused_while_another_command_uses_the_default() {
    let dir = temp_config_dir();
    set(dir.path(), "palette:open", None).unwrap();
    set(dir.path(), "go:review", Some("CmdOrCtrl+K")).unwrap();
    assert_eq!(
        refusal(reset(dir.path(), "palette:open")),
        "⌘K is already used by Review Lines"
    );
    assert_eq!(shortcut(dir.path(), "palette:open"), None);
}

#[test]
fn an_unknown_command_is_not_found() {
    let dir = temp_config_dir();
    assert!(matches!(
        set(dir.path(), "no.such.command", Some("CmdOrCtrl+Alt+Q")),
        Err(AppError::NotFound(_))
    ));
    assert!(matches!(
        reset(dir.path(), "no.such.command"),
        Err(AppError::NotFound(_))
    ));
    assert!(matches!(
        set(dir.path(), "no.such.command", None),
        Err(AppError::NotFound(_))
    ));
    assert!(!dir.path().join(FILE_NAME).exists());
}

#[test]
fn an_unknown_command_is_not_found_whatever_the_edit_takes() {
    let dir = temp_config_dir();
    let keys = keys(dir.path());
    assert!(matches!(
        reassign_with(&keys, "no.such.command", "CmdOrCtrl+Alt+Q", &["go:today"]),
        Err(AppError::NotFound(_))
    ));
    assert!(matches!(
        reset_with(&keys, "no.such.command", &["go:today"]),
        Err(AppError::NotFound(_))
    ));
}

#[test]
fn a_set_edit_from_the_page_gives_a_free_key_to_the_command() {
    let dir = temp_config_dir();

    edit_with(
        &keys(dir.path()),
        json!({
            "action": "set",
            "command": "go:review",
            "binding": "Mod+Alt+Q",
            "takenFrom": []
        }),
    )
    .unwrap();

    assert_eq!(file_of(dir.path()), json!({ "go:review": "Mod+Alt+Q" }));
}

#[test]
fn a_set_edit_for_a_key_another_command_holds_is_refused_without_taken_from() {
    let dir = temp_config_dir();

    assert_eq!(
        refusal(set(dir.path(), "go:review", Some("CmdOrCtrl+K"))),
        "⌘K is already used by Command Palette…"
    );

    assert_eq!(
        shortcut(dir.path(), "palette:open").as_deref(),
        Some("Mod+K")
    );
    assert_eq!(shortcut(dir.path(), "go:review"), None);
    assert!(!dir.path().join(FILE_NAME).exists());
}

#[test]
fn a_set_edit_with_taken_from_moves_the_key_and_leaves_the_holder_without_one() {
    let dir = temp_config_dir();

    reassign_with(
        &keys(dir.path()),
        "go:review",
        "CmdOrCtrl+K",
        &["palette:open"],
    )
    .unwrap();

    assert_eq!(shortcut(dir.path(), "go:review").as_deref(), Some("Mod+K"));
    assert_eq!(shortcut(dir.path(), "palette:open"), None);
}

#[test]
fn a_clear_edit_from_the_page_removes_the_default_shortcut() {
    let dir = temp_config_dir();

    edit_with(
        &keys(dir.path()),
        json!({ "action": "clear", "command": "edit:undo" }),
    )
    .unwrap();

    assert_eq!(file_of(dir.path()), json!({ "edit:undo": null }));
    assert_eq!(shortcut(dir.path(), "edit:undo"), None);
}

#[test]
fn a_reset_edit_from_the_page_brings_back_the_default() {
    let dir = temp_config_dir();
    set(dir.path(), "go:today", Some("CmdOrCtrl+Alt+T")).unwrap();

    edit_with(
        &keys(dir.path()),
        json!({ "action": "reset", "command": "go:today", "takenFrom": [] }),
    )
    .unwrap();

    assert_eq!(file_of(dir.path()), json!({}));
    assert_eq!(shortcut(dir.path(), "go:today").as_deref(), Some("Mod+1"));
}

#[test]
fn a_reset_edit_with_taken_from_takes_the_default_from_the_command_holding_it() {
    let dir = temp_config_dir();
    set(dir.path(), "palette:open", None).unwrap();
    set(dir.path(), "go:review", Some("CmdOrCtrl+K")).unwrap();

    reset_with(&keys(dir.path()), "palette:open", &["go:review"]).unwrap();

    assert_eq!(
        shortcut(dir.path(), "palette:open").as_deref(),
        Some("Mod+K")
    );
    assert_eq!(shortcut(dir.path(), "go:review"), None);
}

#[test]
fn a_set_edit_with_taken_from_refuses_a_key_without_command_control_or_option() {
    let dir = temp_config_dir();
    for (binding, label) in [("K", "K"), ("Shift+K", "⇧K")] {
        assert_eq!(
            refusal(reassign_with(
                &keys(dir.path()),
                "go:review",
                binding,
                &["palette:open"]
            )),
            format!("{label} needs ⌘, ⌃ or ⌥ and one key"),
            "{binding:?}"
        );
    }
    assert!(!dir.path().join(FILE_NAME).exists());
}

#[test]
fn a_set_edit_with_taken_from_refuses_a_key_a_menu_cannot_show() {
    let dir = temp_config_dir();
    for binding in ["Alt+R", "CmdOrCtrl+Ü"] {
        assert!(
            matches!(
                reassign_with(&keys(dir.path()), "go:review", binding, &["palette:open"]),
                Err(AppError::InvalidInput(_))
            ),
            "{binding}"
        );
    }
    assert!(!dir.path().join(FILE_NAME).exists());
}
