# 0046. Commands are a catalog with colon ids; page keys are fixed

## Status

Accepted (2026-11-13). Inherited from the family catalog (app-blueprint: `commands-in-rust`, the *catalog*
option); reference: DataBee ADR 0036, Taskboard ADR 0012.
Changed 2026-11-15: the full bus of 0008 became the catalog, and page keys are no longer rebindable; links
moved to ADR 0087.
Changed 2026-12-11: the catalog runs on Burrow's command bus and keybindings store (family decision D5);
default keys moved from the registrations to the menu items.

## Context

Import Statement, Add Invoice PDF and New Subscription are reachable from the + New menu, the menu bar, the
palette, shortcuts and the CLI; they must not drift. No Hamster command takes an argument or needs an enabled
state. Review's A, S, I, J are mnemonic letters printed on the very buttons they press, built per line from the
choices.

## Decision

- The catalog is registered on Burrow's `CommandBus<AppHandle, AppError, Text>` (`commands::bus()`): each
  command has its colon id, a title in both languages (Hamster's `Text`, so a missing translation does not
  compile) and its work: page commands go to the main window, `app:settings` opens
  Settings, and actions that work with the window hidden (Help → Open Log Folder and Show Data Folder) run in
  Rust. Menus, the palette, shortcuts and `hamster run <id>` run commands by id. Links never run a command
  (ADR 0087). A command's default key sits on its menu item (`menu::menus`), the table Burrow's
  `KeyDefaults` is built from.
- The owner's keys live in Burrow's `KeybindingsStore` (`keybindings.json`, stored as `Mod+Shift+K`; an older
  file in accelerator spelling loads as it is and is rewritten with the first edit). Hamster's rules sit on top:
  a key needs ⌘, ⌃ or ⌥ and must fit on a menu item (so ⌥ alone is refused), and a key another command holds
  is refused unless reassigned.
- Ids use the family's colon form: `go:today`, `statement:import`, `document:add`, `subscription:new`,
  `edit:undo`, `app:settings`, `app:logs`, `app:data`. `keybindings.json` written with the old dotted ids is
  carried over on load.
- Page keys are fixed and listed read-only on Settings → Shortcuts, grouped by the page they work on.
- Settings → Shortcuts asks before taking a key another command holds and moves it in one save (Reassign).

- Rejected: a handler wired per surface (the surfaces drift).
- Rejected: everything in the page (actions would not work with the window hidden).
- Rejected: the full bus with title, help, enabled check and a `CommandBus<H: Host>` trait of Hamster's own
  (0008, 2026-11-13): nothing needed arguments or enabled states. Burrow's shared bus replaced the catalog of
  2026-11-15 so the family keeps one bus (2026-12-11).
- Rejected: dotted ids (`go.today`): Hamster alone would spell ids differently.
- Rejected: rebindable page keys (`page:<id>` in Settings → Shortcuts): the letter on the button would no longer
  match the key.

## Consequences

- Actions work with the window hidden; each new action is one catalog entry plus its menu row.
- `hamster run go.today` became `hamster run go:today`; a minor release.
- A command that needs an argument or an enabled state uses the bus's families and checks, recorded here.
- A `keybindings.json` changed by this version is in Burrow's `Mod+…` form, which an older Hamster cannot
  read: going back to an older build loses the owner's own keys.
