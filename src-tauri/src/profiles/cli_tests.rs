use super::*;
use crate::error::ErrorKind;
use crate::profiles::{Profile, Profiles};
use crate::test_support::temp_config_dir;
use serde_json::json;

fn setup() -> (tempfile::TempDir, Profile) {
    let dir = temp_config_dir();
    let active = crate::profiles::open(dir.path(), "Demo").unwrap();
    let demo = crate::profiles::load(dir.path()).profiles.remove(0);
    assert_eq!(demo.id, active.id);
    (dir, demo)
}

fn request_add(name: &str, switch: bool) -> ProfileRequest {
    ProfileRequest::Add {
        name: name.into(),
        switch,
    }
}

fn request_switch(name: &str) -> ProfileRequest {
    ProfileRequest::Switch { name: name.into() }
}

fn request_rename(name: &str, to: &str) -> ProfileRequest {
    ProfileRequest::Rename {
        name: name.into(),
        to: to.into(),
    }
}

#[test]
fn list_answers_the_active_id_and_every_profile() {
    let (dir, demo) = setup();
    let alex = crate::profiles::add(dir.path(), "Alex").unwrap();

    let answer = answer(dir.path(), &ProfileRequest::List).unwrap();

    assert_eq!(
        answer,
        json!({
            "active": demo.id,
            "profiles": [
                { "id": demo.id, "name": "Demo" },
                { "id": alex.id, "name": "Alex" }
            ]
        })
    );
}

#[test]
fn list_on_an_unparsable_profiles_file_answers_no_profiles_and_leaves_the_file_in_place() {
    let dir = temp_config_dir();
    let path = dir.path().join(crate::profiles::FILE_NAME);
    std::fs::write(&path, "{ not json").unwrap();

    let answer = answer(dir.path(), &ProfileRequest::List).unwrap();

    assert_eq!(answer, json!({ "active": "", "profiles": [] }));
    assert_eq!(std::fs::read(&path).unwrap(), b"{ not json");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn switch_activates_the_profile_found_ignoring_case_and_spaces() {
    let (dir, demo) = setup();
    let alex = crate::profiles::add(dir.path(), "Alex").unwrap();

    let answer = answer(dir.path(), &request_switch("  aLEX ")).unwrap();

    assert_eq!(answer, json!({ "id": alex.id, "name": "Alex" }));
    assert_eq!(crate::profiles::load(dir.path()).active, alex.id);
    assert_ne!(alex.id, demo.id);
}

#[test]
fn switching_to_an_unknown_name_is_not_found_and_keeps_the_active_profile() {
    let (dir, demo) = setup();

    let err = answer(dir.path(), &request_switch("Casey")).unwrap_err();

    assert_eq!(err.kind(), ErrorKind::NotFound);
    assert_eq!(crate::profiles::load(dir.path()).active, demo.id);
}

#[test]
fn add_without_switch_makes_a_profile_with_its_own_folder_and_keeps_the_active_one() {
    let (dir, demo) = setup();

    let answer = answer(dir.path(), &request_add("Casey", false)).unwrap();

    let saved = crate::profiles::load(dir.path());
    let casey = saved.profiles[1].clone();
    assert_eq!(answer, json!({ "id": casey.id, "name": "Casey" }));
    assert_eq!(casey.name, "Casey");
    assert_eq!(saved.active, demo.id);
    assert!(crate::profiles::dir(dir.path(), &casey.id).is_dir());
}

#[test]
fn add_with_switch_makes_the_new_profile_active() {
    let (dir, _) = setup();

    let answer = answer(dir.path(), &request_add("Casey", true)).unwrap();

    let saved = crate::profiles::load(dir.path());
    assert_eq!(answer["id"].as_str(), Some(saved.active.as_str()));
    assert_eq!(answer["name"], "Casey");
    assert_eq!(saved.profiles.len(), 2);
}

#[test]
fn adding_a_taken_name_is_invalid_input_with_or_without_switch() {
    let (dir, _) = setup();

    for switch in [false, true] {
        let err = answer(dir.path(), &request_add(" demo ", switch)).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidInput, "{switch}");
    }
    assert_eq!(crate::profiles::load(dir.path()).profiles.len(), 1);
}

#[test]
fn rename_answers_the_profile_with_its_new_name() {
    let (dir, demo) = setup();

    let answer = answer(dir.path(), &request_rename("demo", "Casey")).unwrap();

    assert_eq!(answer, json!({ "id": demo.id, "name": "Casey" }));
    assert_eq!(
        crate::profiles::load(dir.path()),
        Profiles {
            active: demo.id.clone(),
            profiles: vec![Profile {
                id: demo.id,
                name: "Casey".into()
            }]
        }
    );
}

#[test]
fn renaming_an_unknown_profile_is_not_found() {
    let (dir, _) = setup();

    let err = answer(dir.path(), &request_rename("Casey", "Alex")).unwrap_err();

    assert_eq!(err.kind(), ErrorKind::NotFound);
}

#[test]
fn renaming_to_a_name_another_profile_has_is_invalid_input() {
    let (dir, _) = setup();
    crate::profiles::add(dir.path(), "Alex").unwrap();

    let err = answer(dir.path(), &request_rename("Demo", "ALEX")).unwrap_err();

    assert_eq!(err.kind(), ErrorKind::InvalidInput);
    assert_eq!(
        crate::profiles::load(dir.path())
            .profiles
            .into_iter()
            .map(|p| p.name)
            .collect::<Vec<_>>(),
        ["Demo", "Alex"]
    );
}

#[test]
fn delete_answers_the_profile_and_its_archive_and_removes_the_profile() {
    let (dir, demo) = setup();
    let alex = crate::profiles::add(dir.path(), "Alex").unwrap();

    let answer = answer(
        dir.path(),
        &ProfileRequest::Delete {
            name: " alex ".into(),
        },
    )
    .unwrap();

    let archive = dir
        .path()
        .join("profiles")
        .join(format!("Alex-{}-1.zip", alex.id));
    assert_eq!(
        answer,
        json!({ "id": alex.id, "name": "Alex", "archive": archive })
    );
    assert!(archive.is_file());
    assert_eq!(crate::profiles::load(dir.path()).profiles, [demo]);
}

#[test]
fn deleting_an_unknown_name_is_not_found() {
    let (dir, _) = setup();

    let err = answer(
        dir.path(),
        &ProfileRequest::Delete {
            name: "Casey".into(),
        },
    )
    .unwrap_err();

    assert_eq!(err.kind(), ErrorKind::NotFound);
    assert_eq!(crate::profiles::load(dir.path()).profiles.len(), 1);
}

#[test]
fn deleting_the_active_profile_is_invalid_input() {
    let (dir, _) = setup();

    let err = answer(
        dir.path(),
        &ProfileRequest::Delete {
            name: "Demo".into(),
        },
    )
    .unwrap_err();

    assert_eq!(err.kind(), ErrorKind::InvalidInput);
    assert_eq!(crate::profiles::load(dir.path()).profiles.len(), 1);
}

fn request_delete(name: &str) -> ProfileRequest {
    ProfileRequest::Delete { name: name.into() }
}

#[test]
fn answer_alone_refuses_changes_while_another_process_holds_the_instance_lock() {
    let (dir, demo) = setup();
    let alex = crate::profiles::add(dir.path(), "Alex").unwrap();
    let _held = crate::instance::lock(dir.path()).unwrap().unwrap();

    for request in [
        request_delete("Alex"),
        request_rename("Alex", "Casey"),
        request_switch("Alex"),
        request_add("Casey", false),
    ] {
        let err = answer_alone(dir.path(), &request).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidInput, "{request:?}");
    }

    assert_eq!(
        crate::profiles::peek(dir.path()),
        Profiles {
            active: demo.id.clone(),
            profiles: vec![demo, alex.clone()]
        }
    );
    assert!(crate::profiles::dir(dir.path(), &alex.id).is_dir());
}

#[test]
fn answer_alone_deletes_a_profile_when_no_one_holds_the_instance_lock() {
    let (dir, demo) = setup();
    let alex = crate::profiles::add(dir.path(), "Alex").unwrap();

    let answer = answer_alone(dir.path(), &request_delete("Alex")).unwrap();

    assert_eq!(answer["id"], json!(alex.id));
    assert_eq!(answer["name"], "Alex");
    assert_eq!(crate::profiles::peek(dir.path()).profiles, [demo]);
}

#[test]
fn answer_alone_releases_the_instance_lock_when_it_is_done() {
    let (dir, _) = setup();
    crate::profiles::add(dir.path(), "Alex").unwrap();

    answer_alone(dir.path(), &request_rename("Alex", "Casey")).unwrap();

    assert!(crate::instance::lock(dir.path()).unwrap().is_some());
}

#[test]
fn answer_alone_lists_profiles_while_the_instance_lock_is_held() {
    let (dir, demo) = setup();
    let _held = crate::instance::lock(dir.path()).unwrap().unwrap();

    let answer = answer_alone(dir.path(), &ProfileRequest::List).unwrap();

    assert_eq!(
        answer,
        json!({ "active": demo.id, "profiles": [{ "id": demo.id, "name": "Demo" }] })
    );
}

#[test]
fn to_confirm_finds_an_inactive_profile_ignoring_case_and_spaces() {
    let (dir, _) = setup();
    let alex = crate::profiles::add(dir.path(), "Alex").unwrap();
    let profiles = crate::profiles::load(dir.path());

    assert_eq!(to_confirm(&profiles, "  aLEX "), Some(alex));
}

#[test]
fn to_confirm_asks_about_nothing_for_the_active_or_an_unknown_profile() {
    let (dir, _) = setup();
    crate::profiles::add(dir.path(), "Alex").unwrap();
    let profiles = crate::profiles::load(dir.path());

    for name in ["Demo", " demo ", "Casey", ""] {
        assert_eq!(to_confirm(&profiles, name), None, "{name:?}");
    }
}

#[test]
fn add_keeps_the_active_profile_and_named_finds_case_insensitively() {
    let (dir, demo) = setup();

    let casey = crate::profiles::add(dir.path(), "Casey").unwrap();

    let profiles = crate::profiles::load(dir.path());
    assert_eq!(profiles.active, demo.id);
    assert_eq!(crate::profiles::named(&profiles, " CASEY ").unwrap(), casey);
    assert_eq!(
        crate::profiles::named(&profiles, "Alex")
            .unwrap_err()
            .kind(),
        ErrorKind::NotFound
    );
}
