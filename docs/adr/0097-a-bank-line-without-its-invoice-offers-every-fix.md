# 0097. A bank line without its invoice offers every fix in one menu

## Status

Accepted (2026-11-28). Hamster's own.

## Context

A bank line that needs an invoice showed one button in the tax year's Needs attention list, Attach PDF…, which
opens a file. The invoice is often already here as a draft without a bank line, and sometimes the line itself
needs another look or a change.

## Decision

- The row's button is **Assign**, a menu: Attach PDF… (as before); "Give to an open document" with the year's
  drafts without a bank line, newest first (`documents::open::for_year`, command `documents_open`; choosing one
  links the line, undoable); Edit Bank Line…; Show Bank Line.
- **Show Bank Line** opens the line's account (`line_account`) with the line in the middle of the window,
  flashed once (`Route` account `lineId`); **Edit Bank Line…** does the same and opens its change sheet
  (`edit`). Ignoring the line is part of that sheet.
- Rows of an open document keep Open Draft; an amount without its evidence keeps Attach PDF….

## Consequences

- The Today page's step for missing invoices opens this list, so its lines get the same menu.
