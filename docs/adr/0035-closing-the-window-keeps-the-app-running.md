# 0035. Closing the window keeps the app running in the Dock

## Status

Accepted (2026-11-13). Inherited from the family catalog (app-blueprint: `closing-keeps-running`); reference implementation: Taskboard ADR 0016.
Changed 2026-11-13: reminders are told by the running app (ADR 0092), not scheduled ahead in the notification
center.

## Context

Hamster is opened for the monthly ritual and now and then to add an invoice; reminders are local notifications.

## Decision

- Hamster is a Dock app. Closing the main window or Settings hides it; only Quit ends the app; `RunEvent::ExitRequested` without a code is ignored. Windows are declared `visible: false` and shown by Rust. The Dock icon, `hamster show` or `focus` brings the window back. No tray, no login item.
- Reminders are told by the running app when they fall due (ADR 0092); one that falls due while Hamster is quit is told at the next launch.

- Rejected: Menu-bar app: nothing needs to run all day.
- Rejected: scheduling reminders ahead with the macOS notification center: the family's notification plugin
  can't schedule on macOS (ADR 0092).

## Consequences

- Notifications need the owner's permission once per signing identity.
