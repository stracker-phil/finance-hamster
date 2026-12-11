# 0093. Notifications must be persistent, and Hamster checks it

## Status

Accepted (2026-11-28). Inherited from the family catalog (app-blueprint: `notifications-must-stay`).

## Context

macOS shows a new app's notifications as Temporary banners. A reminder told while the owner is away disappears
after a few seconds and is easy never to see. Reminders are only worth something when they stay until read.

## Decision

- **Hamster reads its notification settings** from the UserNotifications framework
  (`platform::notifications::read`: authorization and alert style) at launch, every half hour with the
  reminders and whenever a window gains focus, and keeps the answer in `notify::Notifier`
  (`notify::Permission`: persistent, temporary, off, not asked, unknown). A change emits
  `notifications_changed`.
- **Anything but Persistent is a problem** (unknown is not): the Today page puts a step first, and Settings →
  Reminders shows the state at its top. Its button shows macOS's question when it never asked, then opens
  Hamster's page in System Settings → Notifications (`fix_notifications`). macOS lets no app set the style.
- The bundle's `Info.plist` asks for alerts (`NSUserNotificationAlertStyle`), so a new install starts as
  Persistent where macOS honours it.
- The debug build reads its real settings only with `HAMSTER_NOTIFICATIONS=system`; otherwise it counts as
  persistent, or as the state the variable names (ADR 0022).

## Consequences

- The framework stops a process without a bundle, so only the bundled app reads it; tests cover the mapping.
