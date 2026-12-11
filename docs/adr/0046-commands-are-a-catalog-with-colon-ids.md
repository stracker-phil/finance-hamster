# 0046. Commands are a catalog with colon ids; page keys are fixed

## Status

Accepted (2026-11-13). Inherited from the family catalog (app-blueprint: `commands-in-rust`, the *catalog*
option); reference: DataBee ADR 0036, Taskboard ADR 0012.
Changed 2026-11-15: the full bus of 0008 became the catalog, and page keys are no longer rebindable; links
moved to ADR 0087.

## Context

Import Statement, Add Invoice PDF and New Subscription are reachable from the + New menu, the menu bar, the
palette, shortcuts and the CLI; they must not drift. No Hamster command takes an argument or needs an enabled
state. Review's A, S, I, J are mnemonic letters printed on the very buttons they press, built per line from the
choices.

## Decision

- `commands::COMMANDS` is a catalog: id, title, default accelerator and who runs it (`Runs::Page`,
  `Runs::Settings`, `Runs::Rust` for actions that work with the window hidden, such as Help → Open Log Folder
  and Show Data Folder). Menus, the palette, shortcuts and `hamster run <id>` run commands by id. Links never
  run a command (ADR 0087).
- Ids use the family's colon form: `go:today`, `statement:import`, `document:add`, `subscription:new`,
  `edit:undo`, `app:settings`, `app:logs`, `app:data`. `keybindings.json` written with the old dotted ids is
  carried over on load.
- Page keys are fixed and listed read-only on Settings → Shortcuts, grouped by the page they work on.
- Settings → Shortcuts asks before taking a key another command holds and moves it in one save (Reassign).

- Rejected: a handler wired per surface (the surfaces drift).
- Rejected: everything in the page (actions would not work with the window hidden).
- Rejected: the full bus with title, help, enabled check and a `CommandBus<H: Host>` trait (0008, 2026-11-13):
  nothing needs arguments or enabled states yet.
- Rejected: dotted ids (`go.today`): Hamster alone would spell ids differently.
- Rejected: rebindable page keys (`page:<id>` in Settings → Shortcuts): the letter on the button would no longer
  match the key.

## Consequences

- Actions work with the window hidden; each new action is one catalog entry plus its menu row.
- `hamster run go.today` became `hamster run go:today`; a minor release.
- A command that needs an argument or an enabled state is the moment to grow the full bus, recorded here.
