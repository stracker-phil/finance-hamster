# 0092. The previous month is reminded until it is done

## Status

Accepted (2026-11-28). Hamster's own. Amends 0042 ("each reminder is told once").

## Context

The monthly ritual is easy to postpone. The import reminder (0042) is told once, N days after an account's last
statement ends, and a single notification is easy to miss.

## Decision

- **From the 7th of a month** the month reminder is due while the previous month is not done: an account's
  statements stop before its last day, or a line dated up to that day waits in Review (lines before the first
  tax year don't count). An account without statements, opened after that day, or closed before it (then up
  to its closing day) doesn't hold it up.
- It names what is missing: the accounts behind and the lines waiting.
- **It repeats every 48 hours** while it stays due: `reminders::Due.every`; `reminders.json` keeps the last
  time under `last` beside the once-only keys under `sent`. Its key is `month:<YYYY-MM>`.
- Settings → Reminders → Statements turns it off ("Finish the previous month"), on by default.

## Consequences

- A statement cycle that doesn't end with the calendar month keeps the reminder due until the statement that
  covers the month's last day is imported.
- The repeat follows the half-hour check, so it comes up to 30 minutes after the 48 hours have passed.
