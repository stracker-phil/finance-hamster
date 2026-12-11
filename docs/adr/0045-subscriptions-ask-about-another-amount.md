# 0045. Subscriptions match their own charges at the plan's amount, one per period, and ask about another

## Status

Accepted (2026-11-13). Hamster's own. Follows the approved mockups (frames 9, 15, 16, 20, 24).
Changed 2026-11-14: the amount tolerance (a fixed amount in 0041, then a percentage in 0044) gave way to asking
about another amount; one charge per period.
Changed 2026-12-10: the bank text may be empty (ADR 0118).

## Context

A subscription has a history of plans (name, amount, currency, interval, start, end). Its charges should link
automatically when a statement is imported, a price change should surface instead of silently linking or
silently dropping, and old charges must stay with the plan they were paid under. A tolerance would have to be
chosen before anyone knows how the price moves, and it books a different amount silently. A second charge from
the same service a day after the first is rarely the subscription again.

## Decision

- **A subscription carries its own match**: bank text (contained, case-insensitive; empty means it is never
  looked for, ADR 0118). It is not a row in the Rules list.
- **The amount is checked against the plan in effect on the line's date** (the plan covering it, else the last
  one started before it, else the first). A foreign-currency plan compares the bank line's original amount in
  that currency. Ended subscriptions match nothing after their end date.
- **Only the plan's exact amount is booked on its own.** A charge whose text matches at another amount waits in
  Review as "Is this <subscription>?": Yes, new price (Change Plan from that charge), Yes, this once (a one-off
  linked by hand), or No (the line is asked like any other; not stored). **Exact amount only**
  (`subscriptions.exact_only`) is the one switch: such a subscription never asks.
- **One charge per period.** A subscription takes no line closer than 20 days (monthly), 60 (quarterly) or 240
  (yearly) to a charge it already has, booked or linked by hand. Lines are settled oldest first, exact amounts
  before questions, so an odd amount can't take the real charge's slot.
- **Matching runs with the rules**: `rules::apply` asks the rules first (first match wins), then the
  subscriptions for lines no rule decides. Such a decision stores the subscription's id in `rule_id`, so it is
  not a hand decision and Re-run keeps it current. Every subscription write re-matches all lines in the same op,
  against the subscriptions as they will be (`apply::changes_with`), so undo restores both.
- **Change Plan** ends the current plan the day before the new start; **Edit** fixes the current plan in place;
  **End** sets an end date and nothing is deleted; **Delete** removes the subscription, its plans and the hand
  decisions linking it, so its charges return to Review.
- **ANV subscriptions** name an item; each charge then counts as an ANV payment on that item, needing its
  invoice like any other ANV line.
- The tolerance columns (`tolerance_cents`, `tolerance_percent`) stay unused for the journal's older ops.

- Rejected: a tolerance as a fixed amount in the plan's currency (0041, 2026-11-13) or as a percentage of the
  plan (0044, 2026-11-14): a number to guess upfront that books silently.
- Rejected: a learned tolerance from past charges: the same silent booking, just harder to explain.

## Consequences

- One matching engine decides every automatic line; a subscription's own text never shows in Settings → Rules.
- A plan change never rewrites history: charges before the new start stay linked to the old plan.
- A subscription whose amount varies every month asks every month; Yes, this once is one key.
