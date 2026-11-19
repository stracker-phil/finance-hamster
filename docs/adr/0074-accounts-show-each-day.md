# 0074. Accounts show each day of the year

## Status

Accepted (2026-11-19). Hamster's own. Supersedes the month pills of 0059; its year stepper and today's account
states stay.

## Context

Each account showed one pill per month: full, partly covered, missing or before the first statement. "Partly"
didn't say which days, and whether a month's lines were decided showed only in the account's state tag.

## Decision

- One box per day, in a grid of one column per week with Monday on top, January 1 to December 31
  (`statements::days`). Month labels sit over the column of each month's first day.
- A day is:
  - done: a statement covers it and every line on it is decided, or it has no lines;
  - waiting: covered, with lines still in Review;
  - missing: no statement covers it, though a newer one exists (a hole in the chain);
  - not imported yet: after the newest statement, up to today;
  - still ahead: after today, an outline only;
  - outside: before the account was opened or after it was closed, drawn as an empty slot.
- An account has optional "Opened on" and "Closed on" dates (`accounts.opened_on`, `accounts.closed_on`). Without
  an opening date, it counts from January 1 of its first statement's year.
- Done days are shaded by line count on a fixed scale (none, 1, 2 to 3, 4 and more), so a day keeps its shade
  until its own lines change; waiting is one strong blue whatever the count, so a single open line never fades.
- The colors are fixed palette tokens (`--day-*`), not the accent or the account's tile color.
- Hovering a month label or a day fades the other months in every row. Each day's tooltip names it, its lines,
  how many wait and the statement. Clicking a day with lines opens the account with the date condition "on" that
  day (0070).

- Rejected: one 2px-wide strip of 365 days: about 1,180px with gaps, wider than the row at the default window
  size, and too thin to point at.

## Consequences

- The coverage reads a count of lines per day for each account and year.
- Days are not focusable; the keyboard opens the account through its row.
