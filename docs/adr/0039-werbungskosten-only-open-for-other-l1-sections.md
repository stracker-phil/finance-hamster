# 0039. Werbungskosten only, open for other L1 sections

## Status

Accepted (2026-11-13). Hamster's own.
Changed 2026-11-13: what makes a payment count and "reported by others" are fields of the rules format (ADR
0051); this record keeps the scope.

## Context

The owner wants Hamster to prepare the whole ANV, but tracks nothing outside the Werbungskosten today:
Sonderausgaben such as donations and Kirchenbeitrag are mostly reported to the tax office by the recipients,
and there are no Außergewöhnliche Belastungen or Absetzbeträge to record. Many of these would show up as bank
lines anyway, so adding them later should be configuration, not a new feature.

## Decision

- Hamster ships with the Werbungskosten part of the L1 only. Sonderausgaben, Außergewöhnliche Belastungen
  and Absetzbeträge are not seeded, shown or planned before 1.0.
- The model stays open for them: every rules item belongs to a **section** (Werbungskosten today; more
  sections are rules data), and the tax year page groups items by section, shown only once a second one has
  an entry.
- What makes a payment count is the item's `evidence` (`required`, `optional`, `none`), and an item others
  report is the kind `reportedByOthers`: its total is shown for checking and has no copy value (ADR 0051).
- Rules, Review and the tax year page address items by key, never a fixed list of Werbungskosten pools.

- Rejected: modelling the other sections now: nothing to track, and it would add pages before 1.0.
- Rejected: a Werbungskosten-only data model: each later section would need a migration and new code paths.
- Rejected: a "document required / bank line suffices" pair and a "reported by others" flag (2026-11-13):
  replaced by `evidence` and the kind above.

## Consequences

- Adding a section later means a rules edit, plus UI only where a new item kind appears.
