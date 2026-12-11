//! ADR 0117: the only network request is ureq's fetch of the ECB rates (`rates.rs`), so no other
//! network crate may be declared or resolved.

use std::path::Path;

use burrow_core::no_network::{
    declared_network_dependencies_with, dependency_names, resolved_network_crates_with,
};

const MANIFEST_DIR: &str = env!("CARGO_MANIFEST_DIR");
const ALLOWED: [&str; 1] = ["ureq"];

#[test]
fn the_manifest_declares_no_network_dependency_but_ureq() {
    let manifest = std::fs::read_to_string(Path::new(MANIFEST_DIR).join("Cargo.toml")).unwrap();
    assert!(dependency_names(&manifest).iter().any(|n| n == "tauri"));
    assert_eq!(declared_network_dependencies_with(&manifest, &[]), ALLOWED);
}

#[test]
fn the_resolved_dependency_tree_has_no_network_crate_but_ureq() {
    let manifest = Path::new(MANIFEST_DIR).join("Cargo.toml");
    assert_eq!(
        resolved_network_crates_with(&manifest, &[]).unwrap(),
        ALLOWED
    );
}
