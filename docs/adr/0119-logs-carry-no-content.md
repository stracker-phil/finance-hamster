# 0119. Logs carry no content

## Status

Accepted (2026-12-11). Inherited from the family catalog (app-blueprint: `logs-carry-no-content`).

## Context

The owner shares the log when something breaks, and log files outlive the data. Error messages name the file
they failed on (a path under the home folder), a server's error names its URL, and serde quotes the value it
could not read. The profile and its database opened before the Tauri builder, so their startup warnings
reached no log at all.

## Decision

- A log line carries kinds, ids, counts and lengths: never a title, a name, a path, a URL or a value read
  from a file. An `AppError` is logged by `kind()`, an I/O error by its `ErrorKind`, a failed ECB fetch by
  status code or class (`rates::fetch_failure`), an unreadable setting by its key.
- Text from outside (the socket, the page) passes `burrow_core::log_text::sanitize_log_text`, which bounds and escapes it.
- The profile and its `AppState` open in `burrow_tauri::log::after_logging`, registered after the log
  plugins (`app::open_profile`), so what they log while opening reaches the log.

## Consequences

A log line says what failed and where in the code, not on which file; the owner's data never travels with a
shared log. Finding the file takes the app itself (the integrity check, the error the page shows).

## Rejected

- Logging the full error text: it names the owner's files and documents.
- Opening the state before the builder: its warnings vanish.
