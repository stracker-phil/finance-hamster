//! Reminders as macOS notifications (ADR 0092). The release build hands them to the notification center; the
//! debug build and tests only record them (ADR 0022). The notifier also keeps what macOS last said Hamster's
//! notifications may do (ADR 0093).

pub mod commands;

use serde::Serialize;
use ts_rs::TS;

use burrow_core::lock::MutexExt;

/// What System Settings → Notifications allows Hamster.
#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum Permission {
    /// Allowed, and each one stays until it is dismissed.
    Persistent,
    /// Allowed, but each one disappears after a few seconds.
    Temporary,
    /// Not allowed, or never shown on the desktop.
    Off,
    /// macOS hasn't asked the owner yet.
    NotAsked,
    /// Not read yet, or macOS didn't answer.
    #[default]
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub title: String,
    pub body: String,
}

/// Keeps what would have been posted, newest last.
#[derive(Default)]
pub struct Notifier {
    recorded: std::sync::Mutex<Vec<Notification>>,
    permission: std::sync::Mutex<Permission>,
}

impl Notifier {
    pub fn post(&self, notification: Notification) {
        // Titles name subscriptions and accounts, which stay out of the log.
        log::info!("Notification recorded");
        self.recorded.lock_unpoisoned().push(notification);
    }

    /// Records it, and in the release build shows it in the notification center.
    pub fn deliver(&self, app: &tauri::AppHandle, notification: Notification) {
        #[cfg(not(debug_assertions))]
        {
            use tauri_plugin_notification::NotificationExt;
            let shown = app
                .notification()
                .builder()
                .title(&notification.title)
                .body(&notification.body)
                .show();
            if let Err(e) = shown {
                log::warn!("Couldn't show a notification: {e}");
            }
        }
        #[cfg(debug_assertions)]
        let _ = app;
        self.post(notification);
    }

    pub fn recorded(&self) -> Vec<Notification> {
        self.recorded.lock_unpoisoned().clone()
    }

    pub fn permission(&self) -> Permission {
        *self.permission.lock_unpoisoned()
    }

    /// Stores the permission macOS reported; true when it changed.
    pub fn set_permission(&self, permission: Permission) -> bool {
        let mut kept = self.permission.lock_unpoisoned();
        let changed = *kept != permission;
        *kept = permission;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(title: &str) -> Notification {
        Notification {
            title: title.into(),
            body: format!("{title} body"),
        }
    }

    #[test]
    fn the_permission_is_unknown_until_read() {
        assert_eq!(Permission::default(), Permission::Unknown);
        assert_eq!(Notifier::default().permission(), Permission::Unknown);
    }

    #[test]
    fn the_permission_serializes_in_camel_case() {
        for (permission, expected) in [
            (Permission::Persistent, "persistent"),
            (Permission::Temporary, "temporary"),
            (Permission::Off, "off"),
            (Permission::NotAsked, "notAsked"),
            (Permission::Unknown, "unknown"),
        ] {
            assert_eq!(
                serde_json::to_value(permission).unwrap(),
                serde_json::json!(expected),
                "{permission:?}"
            );
        }
    }

    #[test]
    fn setting_the_permission_reports_whether_it_changed() {
        let notifier = Notifier::default();
        assert!(notifier.set_permission(Permission::Temporary));
        assert_eq!(notifier.permission(), Permission::Temporary);
        assert!(!notifier.set_permission(Permission::Temporary));
        assert!(notifier.set_permission(Permission::Persistent));
        assert_eq!(notifier.permission(), Permission::Persistent);
    }

    #[test]
    fn a_new_notifier_has_recorded_nothing() {
        assert_eq!(Notifier::default().recorded(), vec![]);
    }

    #[test]
    fn posts_are_recorded_in_order() {
        let notifier = Notifier::default();
        notifier.post(note("First"));
        notifier.post(note("Second"));
        notifier.post(note("First"));
        assert_eq!(
            notifier.recorded(),
            vec![note("First"), note("Second"), note("First")]
        );
    }
}
