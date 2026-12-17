# 0123. The usage log records ids and kinds

## Status

Accepted (2026-12-15). Inherits the family decision `usage-log`.

## Context

The family's apps keep a usage log so that, after some weeks, the logs of all apps can be read side by side.
Burrow ships the writer (`burrow_core::usage`, `burrow_tauri::usage`) and the page's recorders
(`@burrow/ui`).

## Decision

- `src-tauri/src/usage.rs` starts Burrow's log in `<app log dir>/usage/usage-YYYY-MM.jsonl` once the profile
  is open (`app.rs`, `after_logging`); the debug build has its own log dir.
- Rust records the launch (`how`: dock, cli, login) and the quit, each window opening, coming to the front and
  closing, and every command it runs with where it came from: the menu bar (`menu::on_event`), the page
  (`run_command` takes a `via`: palette or button), the CLI (`remote::handle`, a request without a command as
  `cli:<kind>`) and a link (`link:open`). A command is recorded by the id the bus registered it under
  (`usage::command_name` through Burrow's `name_commands_by`): an argument is cut off and an id the bus doesn't
  know is not recorded.
- The page records the page shown (`useRecordedView`), sheets and menus opening and closing
  (`useRecordedOverlays`), a page command run by its own key (`commands/pageCommands.ts`; one Rust sent was
  recorded there already) and the kind of each error toast (`showError`).
- Lines carry ids, kinds and counts only: never a name, an amount, a file or a message (ADR 0119).
- Settings → Privacy & Data → Usage log: "Record usage" (`settings.record_usage`, on by default; off records
  nothing from that moment) and "Show Usage Log" (`app:usage-log`, the folder in Finder). The switch belongs to
  the profile like every setting; a profile switch follows it.

## Consequences

The owner can compare how they use Hamster with the other apps. The log never leaves the Mac and holds
nothing of the owner's data, so it needs no export or delete of its own beyond the folder.
