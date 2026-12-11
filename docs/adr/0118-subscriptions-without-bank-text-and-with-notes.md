# 0118. Subscriptions without bank text, and with notes

## Status

Accepted (2026-12-10). Hamster's own. Changes the match of ADR 0045: the bank text is optional.

## Context

Some subscriptions never show up in a bank statement, such as one paid from a payment service balance or by
someone else; the owner still wants it in the list for its next charge and its reminder. Every subscription
also has facts that belong nowhere else: where to cancel, renew or download invoices, which account pays it.

## Decision

- **The bank text may be empty.** Such a subscription is never looked for in the statements: the matcher skips
  it, the sheet says "Not looked for in the statements: a reminder only", and the panel names it in place of
  the rule and leaves out the charges unless some are linked by hand. No separate switch: the empty field is
  the switch, so no stale text can wait behind it.
- **It is never overdue**: with no statement to confirm a charge, its next charge is the next one still ahead
  (`Running::next_charge`), for the list, the panel and the reminders alike.
- **Notes**: every subscription has a free, multi-line `notes` text, edited in the sheet and shown in the panel
  with selectable text. An `http` or `https` address in it is a link that opens in the browser
  (`subscription_open_link`, which opens only an address found in that subscription's notes); Hamster itself
  loads nothing.

- Rejected: a "Look for it in statements" switch next to the text: two controls for one fact.

## Consequences

- A subscription created without bank text and given one later starts matching at that save, as any edit does.
