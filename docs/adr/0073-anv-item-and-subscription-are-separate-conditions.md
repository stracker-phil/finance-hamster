# 0073. The Account page filters its lines by conditions and sums them

## Status

Accepted (2026-11-19). Adapts Taskboard's filter popover (its ADRs 0024, 0033) to a fixed set of fields.
Changed 2026-11-19: descriptions are searched only in the header field and the listed lines are summed (0071);
one open toggle replaced the show control and yes/no conditions joined (0072); ANV item and subscription
became separate conditions.

## Context

An account's statements hold hundreds of lines a year, and the owner looks for one payment, a range of amounts,
a month, or the lines still waiting for a decision, often to learn a total: all salary payments since April,
all payments to one shop in a year. Across several accounts there was no common list at all.

## Decision

- **All transactions:** the Account page also lists every account's lines (`{ page: "account", accountId: null }`,
  opened from the Accounts page), their statements interleaved by end date and labelled with the account.
- **The header's filter field** is the one place that searches descriptions (merchant, counterparty, booking
  text). Beside it, one icon toggle shows only the lines waiting for a decision.
- **The Filter button** with a count badge opens "Bedingungen", with the hint that the lines meeting all of
  them are shown. Each row is a field, an operator and a value:
  - Account (checkboxes; offered on All transactions only)
  - Amount =, >, < (without sign; two rows give a range)
  - Date on, before, after, in the last N days, in a month (from the months the list has)
  - Direction: incoming or outgoing
  - "ANV-Konto": an ANV item (a subscription that counts on it matches too), and "Gehört zu Abo": a
    subscription, each with its own pop-up of plain names (`AccountLines.items`, `AccountLines.subscriptions`)
  - "Hat keinen Beleg" (ANV lines with no document linked) and "Ist nicht ignoriert" (leaves out ignored lines
    and transfers)
  A row still being typed narrows nothing. Every change applies at once; Clear removes the rows. The badge
  counts every condition; the open toggle shows by its pressed state.
- **One filter for the session:** the same conditions hold on every account's list and on All transactions,
  kept in the store until the app quits; nothing is saved.
- **The sum:** while anything narrows the list, a line above the lines shows how many are listed, the incoming
  and the outgoing sum (each only when there are such lines) and the net total (`AccountLines.summary`).
- **Rust filters** (`statements::line_filter`, ADR 0001): the page sends the filter with `account_lines`. Rust
  decides each line's facts once (`LineFacts`: status, item, subscription, whether a document is linked) and
  every condition reads them. A statement without a kept line is left out while anything narrows.

- Rejected: a Description condition (0070): the header field already searches the same text.
- Rejected: a three-way show control All / Without ignored / Open (0070): hiding ignored lines is a yes/no
  narrowing like the others; only the open lines deserve a toggle (0072).
- Rejected: one "Counts as" pop-up for ANV items and subscriptions (0072): told apart only by a prefix in each
  label.
- Rejected: saved filters per view with Save and Revert, as in Taskboard: the fields are fixed.

## Consequences

- Transfers between own accounts count in the sum like any line; "Ist nicht ignoriert" leaves them out.
