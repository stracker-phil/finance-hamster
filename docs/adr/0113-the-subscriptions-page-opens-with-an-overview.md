# 0113. The Subscriptions page opens with an overview

## Status

Accepted (2026-12-03). Hamster's own. Refines the Subscriptions page of the approved mockups (frame 9).

## Context

The page listed the subscriptions by next charge under one summary line. It didn't say what they cost per year,
how the charges went over the last months or what each category costs, and a charge that was due but not yet in
a statement fell into "Next 7 days".

## Decision

- Above the list (`subscriptions/overview.rs`, `src/subscriptions/Overview.tsx`): tiles for the active count,
  the cost per month and per year (from the plans) and what the last twelve months' bank lines charged; a bar
  per month for those twelve months, this month lighter as it is still running; and a chip per category of an
  active subscription with its monthly cost, plus All. The tiles replace the summary line.
- A chip narrows the list, the tiles and the bars to that category ("No category" for the ones without);
  the choice lasts for the session (`subsCategory`), like the ended section's. Chips are listed by name, so
  they keep their places, and show their state by color only.
- The charged figures count every matched bank line, ended subscriptions included; the cost per month counts
  the active plans, as before.
- A charge whose date has passed without a bank line goes to a group of its own, Overdue, ahead of the next
  seven days; its date carries the year when that differs from today's.
- Bars are plain CSS: no chart library.

## Consequences

- The overview only knows what the statements show: a month not imported yet charges nothing.
