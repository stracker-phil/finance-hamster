//! What macOS allows Hamster's notifications to do, from the UserNotifications framework (ADR 0093). Only a
//! bundled app may ask: the framework stops a process without a bundle, so tests never call `read` or `ask`.

use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_foundation::NSError;
use objc2_user_notifications::{
    UNAlertStyle, UNAuthorizationOptions, UNAuthorizationStatus, UNNotificationSettings,
    UNUserNotificationCenter,
};

use crate::notify::Permission;

/// The notification center answers on its own queue; past this the answer counts as unknown.
const WAIT: Duration = Duration::from_secs(3);
/// macOS's question waits for the owner.
const ASK_WAIT: Duration = Duration::from_secs(60);

pub fn permission(status: UNAuthorizationStatus, style: UNAlertStyle) -> Permission {
    match status {
        UNAuthorizationStatus::NotDetermined => Permission::NotAsked,
        UNAuthorizationStatus::Denied => Permission::Off,
        UNAuthorizationStatus::Authorized
        | UNAuthorizationStatus::Provisional
        | UNAuthorizationStatus::Ephemeral => match style {
            UNAlertStyle::Alert => Permission::Persistent,
            UNAlertStyle::Banner => Permission::Temporary,
            // Allowed, but neither on the desktop: only in the Notification Center.
            _ => Permission::Off,
        },
        _ => Permission::Unknown,
    }
}

/// The permission macOS gives now; Unknown when the notification center doesn't answer within `WAIT`.
pub fn read() -> Permission {
    let (send, receive) = mpsc::channel();
    let handler = RcBlock::new(move |settings: std::ptr::NonNull<UNNotificationSettings>| {
        // SAFETY: the framework passes a valid settings object for the duration of the call.
        let settings = unsafe { settings.as_ref() };
        let _ = send.send(permission(
            settings.authorizationStatus(),
            settings.alertStyle(),
        ));
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .getNotificationSettingsWithCompletionHandler(&handler);
    receive.recv_timeout(WAIT).unwrap_or(Permission::Unknown)
}

/// Shows macOS's one-time question whether Hamster may post notifications; returns once answered or after `ASK_WAIT`.
pub fn ask() {
    let (send, receive) = mpsc::channel();
    let handler = RcBlock::new(move |_granted: Bool, _error: *mut NSError| {
        let _ = send.send(());
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert
                | UNAuthorizationOptions::Sound
                | UNAuthorizationOptions::Badge,
            &handler,
        );
    let _ = receive.recv_timeout(ASK_WAIT);
}

/// System Settings → Notifications → the app with this bundle identifier.
pub fn settings_url(bundle_id: &str) -> String {
    format!("x-apple.systempreferences:com.apple.Notifications-Settings.extension?id={bundle_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const STYLES: [UNAlertStyle; 3] = [
        UNAlertStyle::None,
        UNAlertStyle::Banner,
        UNAlertStyle::Alert,
    ];

    #[test]
    fn an_allowed_app_is_persistent_only_with_alert_style() {
        for status in [
            UNAuthorizationStatus::Authorized,
            UNAuthorizationStatus::Provisional,
            UNAuthorizationStatus::Ephemeral,
        ] {
            assert_eq!(
                permission(status, UNAlertStyle::Alert),
                Permission::Persistent,
                "{status:?} alert"
            );
            assert_eq!(
                permission(status, UNAlertStyle::Banner),
                Permission::Temporary,
                "{status:?} banner"
            );
            assert_eq!(
                permission(status, UNAlertStyle::None),
                Permission::Off,
                "{status:?} none"
            );
        }
    }

    #[test]
    fn a_denied_app_is_off_for_any_style() {
        for style in STYLES {
            assert_eq!(
                permission(UNAuthorizationStatus::Denied, style),
                Permission::Off,
                "{style:?}"
            );
        }
    }

    #[test]
    fn an_app_macos_has_not_asked_yet_is_not_asked_for_any_style() {
        for style in STYLES {
            assert_eq!(
                permission(UNAuthorizationStatus::NotDetermined, style),
                Permission::NotAsked,
                "{style:?}"
            );
        }
    }

    #[test]
    fn the_settings_url_names_the_app_by_bundle_identifier() {
        assert_eq!(
            settings_url("com.example.hamster"),
            "x-apple.systempreferences:com.apple.Notifications-Settings.extension?id=com.example.hamster"
        );
    }
}
