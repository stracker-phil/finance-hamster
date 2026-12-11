# 0053. Hide unused categories per year

## Status

Accepted (2026-11-15). Hamster's own. Extends 0052.
Changed 2026-12-04: what the FinanzOnline view lists moved to ADR 0115; it listed every Kennzahl with 0,00.

## Context

The Categories view lists every visible item of the year's rules. Some never apply to the owner, union dues
for example, so they take space in every year.

## Decision

- **Hiding is the owner's choice per year**, stored in `hidden_items` (year, item key), apart from the rules: it
  doesn't make the year's rules the owner's version, and new built-in rules don't undo it. Each switch is one
  undoable op. The switches sit in the year's sheet in Settings → Tax Rules and behind "Choose Categories…"
  in the tax year's … menu.
- **Only the Categories view reads it.** A hidden category with an entry still shows; the others wait behind
  "N categories hidden · Show". Pickers (Add Document, Review, the Account page) list every item, so nothing
  ever gets stuck.
- **A new year copies the previous year's choice** when it starts.

- Rejected: hiding through `visible: false` in the rules. That hides an item everywhere, including
  FinanzOnline and the pickers, and turns the year's rules into the owner's version.

## Consequences

- The table is a view preference: closing a year doesn't freeze it, and changing it never changes a value.
