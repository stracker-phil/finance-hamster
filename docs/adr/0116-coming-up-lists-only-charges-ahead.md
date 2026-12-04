# 0116. Coming up lists only charges ahead

## Status

Accepted (2026-12-04). Hamster's own. Refines the Today page's upcoming charges (ADR 0041).

## Context

The Today page's "Coming up" took each subscription's next charge as its last matched charge plus the plan's
interval. A charge whose date had passed but that no imported statement showed yet stayed "today" for days,
until the statement came; a subscription paid from an account Hamster doesn't import stayed "today" for good.
The list then showed the same overdue charges instead of the coming ones.

## Decision

- "Coming up" lists the next charges on or after today. A charge whose date passed counts as made, so the
  subscription shows its following one (`Running::next_charge_ahead`: the next charge moved on by the plan's
  interval until it is not in the past).
- "Today" appears only for a charge due today.
- The Subscriptions page keeps its Overdue group (ADR 0113); reminders keep using the next charge as before.

## Consequences

- The Today page only announces what is still ahead; a missing statement shows as a statement step, not as
  charges stuck on "today".
