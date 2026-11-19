# 0070. The Account page filters its lines

## Status

Accepted (2026-11-19). Adapts Taskboard's filter popover (its ADRs 0024, 0033) to a fixed set of fields.

## Context

An account's statements hold hundreds of lines a year, and the owner looks for one payment, a range of amounts,
a month, or the lines still waiting for a decision. Across several accounts there was no common list at all.

## Decision

- **All transactions:** the Account page also lists every account's lines (`{ page: "account", accountId: null }`,
  opened from the Accounts page), their statements interleaved by end date and labelled with the account.
- **Show:** a segmented control beside the header's filter field: All, Without ignored (hides ignored lines and
  transfers), Open (only lines waiting for a decision).
- **Filter popover:** a Filter button with a count badge opens "Show lines where" with condition rows, each a field,
  an operator and a value, all of which must hold:
  - Account (checkboxes; offered on All transactions only)
  - Description (contains, as the header's filter field searches)
  - Amount =, >, < (without sign; two rows give a range)
  - Date on, before, after, in the last N days, in a month (from the months the list has)
  A row still being typed narrows nothing. Every change applies at once; Clear removes the rows.
- **One filter for the session:** the same show choice and conditions hold on every account's list and on All
  transactions, kept in the store until the app quits; nothing is saved.
- **Rust filters** (`statements::line_filter`, ADR 0001): the page sends the filter with `account_lines`, and a
  statement without a kept line is left out while anything narrows.

## Consequences

- Unlike Taskboard, fields are fixed and nothing is saved per view, so there is no Save or Revert.
- The header's filter text and a Description condition both narrow; the text field stays the quick, per-visit one.
