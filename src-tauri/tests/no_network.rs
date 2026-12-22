//! ADR 0117: the only network request is ureq's fetch of the ECB rates (`rates.rs`), so no other
//! network crate may be declared, and the resolved tree holds only ureq and the TLS it brings
//! (rustls is ureq's own TLS, not a second client).

use std::path::Path;

use burrow_core::no_network::{
    declared_network_dependencies_with, dependency_names, resolved_network_crates_with,
};

const MANIFEST_DIR: &str = env!("CARGO_MANIFEST_DIR");
const ALLOWED: [&str; 1] = ["ureq"];
const ALLOWED_RESOLVED: [&str; 2] = ["ureq", "rustls"];

#[test]
fn the_manifest_declares_no_network_dependency_but_ureq() {
    let manifest = std::fs::read_to_string(Path::new(MANIFEST_DIR).join("Cargo.toml")).unwrap();
    assert!(dependency_names(&manifest).iter().any(|n| n == "tauri"));
    assert_eq!(declared_network_dependencies_with(&manifest, &[]), ALLOWED);
}

#[test]
fn the_resolved_dependency_tree_has_no_network_crate_but_ureq_and_its_tls() {
    let manifest = Path::new(MANIFEST_DIR).join("Cargo.toml");
    assert_eq!(
        resolved_network_crates_with(&manifest, &[]).unwrap(),
        ALLOWED_RESOLVED
    );
}
