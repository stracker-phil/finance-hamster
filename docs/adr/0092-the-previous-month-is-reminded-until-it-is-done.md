# 0092. Reminders are told by the running app; the previous month repeats until it is done

## Status

Accepted (2026-11-13). Hamster's own.
Changed 2026-11-28: the month reminder repeats every 48 hours until the previous month is done; every
reminder was told once (0042).

## Context

ADR 0035 first planned to schedule reminders ahead in the notification center so they arrive while Hamster is
not running. The family's notification plugin (`tauri-plugin-notification`, as in Taskboard and Daybook) shows
a notification now; it cannot schedule one on macOS. Hamster is a Dock app that keeps running when its window
closes, so a reminder can be told when it falls due. The monthly ritual is easy to postpone, and a single
notification is easy to miss.

## Decision

- **The running app tells due reminders** at launch and every half hour (`reminders::tell`). A reminder is
  due on its day and stays due until told: renewal (the subscription's reminder before its next charge), a
  price or plan change (a line matching a subscription's text at another amount), an overdue import (N days
  after an account's last statement ends), a statement gap, the filing reminder (1 March after an open year)
  and the December reminder that the tax year ends soon (ADR 0052).
- **Most reminders are told once**, by a key under `sent` in `reminders.json` beside the database. That file
  records notifications, not the owner's data, so it is not journaled.
- **From the 7th of a month the month reminder is due** while the previous month is not done: an account's
  statements stop before its last day, or a line dated up to that day waits in Review (lines before the first
  tax year don't count). An account without statements, opened after that day, or closed before it (then up
  to its closing day) doesn't hold it up. It names the accounts behind and the lines waiting, and **repeats
  every 48 hours** while it stays due (`reminders::Due.every`; the last time under `last`; key
  `month:<YYYY-MM>`).
- **The release build shows them** through `tauri-plugin-notification`; the debug build and tests only record
  them (`notify::Notifier`, ADR 0022). ADR 0093 checks that they stay on screen.
- **Settings → Reminders** holds the default reminder for new subscriptions, price changes on or off, the
  import interval in days, gaps on or off, the tax year reminders and "Finish the previous month" (on by
  default).

- Rejected: a launch agent or helper that schedules with `UNUserNotificationCenter`: more moving parts than
  the job needs, and a second signed binary.
- Rejected: telling the month reminder once (0042, 2026-11-13): a single notification is easy to miss.

## Consequences

- A reminder that falls due while Hamster is quit is told at the next launch.
- Notifications need the owner's permission once per signing identity.
- A statement cycle that doesn't end with the calendar month keeps the month reminder due until the statement
  that covers the month's last day is imported. The repeat follows the half-hour check, so it comes up to 30
  minutes after the 48 hours have passed.
