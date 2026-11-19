# 0071. The filtered lines are summed; descriptions stay in the header field

## Status

Accepted (2026-11-19). Hamster's own. Supersedes the Description condition of 0070.

## Context

The header's filter field on the Account page already searches the merchant, counterparty and booking text, so
0070's Description condition did the same twice. Filtering is often done to learn a total: all salary payments
since April, all payments to one shop in a year.

## Decision

- The Filter popover offers Account (on All transactions), Amount and Date; the header's filter field is the one
  place that searches descriptions.
- While anything narrows the list (the filter text, the show control or a condition), a line above the lines shows
  how many are listed, the incoming and the outgoing sum (each only when there are such lines) and the net total.
  Rust sums the listed lines (`AccountLines.summary`).

## Consequences

- Transfers between own accounts count like any line; "Without ignored" leaves them out of the sum.
