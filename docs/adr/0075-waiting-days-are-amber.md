# 0075. Accounts show each day of one calendar year; waiting days are amber

## Status

Accepted (2026-11-16). Hamster's own.
Changed 2026-11-19: one box per day replaced 0059's month pills, and waiting days are amber; 0074 drew them blue.

## Context

The Accounts page once showed the last twelve months up to today, named by month only: once January came, most
of the year still being wrapped up slid out of view. Then each account showed one pill per month (full, partly
covered, missing); "partly" didn't say which days, and whether a month's lines were decided showed only in the
account's state tag.

## Decision

- Accounts shows January to December of one calendar year. A `‹ 2026 ›` stepper beside the title
  (`YearStepper`) moves to the previous or next year that has a tax year or any data: statements, transactions,
  documents with a pay date, entries, payslips or other documents with a date (`statements::years::shown`). An
  arrow with no such year is disabled and keeps its place. It opens on this year; the year chosen last is kept
  for the session.
- Account states (up to date, behind, a statement missing) and the lines to review stay about today, whichever
  year shows, so nothing pending hides behind the stepper.
- One box per day, in a grid of one column per week with Monday on top (`statements::days`). Month labels are
  centered over the week columns from their first day to the next month's.
- A day is:
  - done: a statement covers it and every line on it is decided, or it has no lines;
  - waiting: covered, with lines still in Review;
  - missing: no statement covers it, though a newer one exists (a hole in the chain);
  - not imported yet: after the newest statement, up to today;
  - still ahead: after today, an outline only;
  - outside: before the account was opened or after it was closed, drawn as an empty slot.
- An account has optional "Opened on" and "Closed on" dates (`accounts.opened_on`, `accounts.closed_on`).
  Without an opening date, it counts from January 1 of its first statement's year.
- Waiting days use the warning amber (`--warning`), the hue Hamster gives things that need the owner, whatever
  the count. Done days are shaded by line count on a fixed scale (none, 1, 2 to 3, 4 and more) in small steps
  close to the lightest green, so a day keeps its shade until its own lines change. The colors are fixed
  palette tokens (`--day-*`), not the accent or the account's tile color.
- Hovering a month label or a day fades the other months in every row. Each day's tooltip names it, its lines,
  how many wait and the statement. Clicking a day with lines opens the account with the date condition "on"
  that day (ADR 0073).

- Rejected: a segmented control with one segment per open tax year: years with statements but no tax year
  would have no segment, and the control would grow every year.
- Rejected: one pill per month (0059, 2026-11-16): "partly" didn't say which days.
- Rejected: one 2px-wide strip of 365 days: wider than the row at the default window size, and too thin to
  point at.
- Rejected: blue for waiting days (0074, 2026-11-19): blue and green read as two kinds of information; neither
  said "your turn".

## Consequences

- An unfinished year stays reachable for as long as its data exists.
- Amber in the grid always means an action; green and gray are information.
- The coverage reads a count of lines per day for each account and year. Days are not focusable; the keyboard
  opens the account through its row.
