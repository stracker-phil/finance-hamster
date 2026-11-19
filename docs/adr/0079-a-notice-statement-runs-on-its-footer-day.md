# 0079. A notice statement runs on its footer's day

## Status

Accepted (2026-11-19). Hamster's own.

## Context

The bank numbers statements that carry only a notice and no booking. They print the balances but no booking
columns, so Hamster didn't recognize them: a single one was refused, and in a batch each was glued onto the
statement before it as an extra page, leaving its number missing in the chain.

## Decision

- A page whose header prints the balances starts a statement, with or without booking columns.
- A statement without bookings runs on the day its footer says it was made; it imports with no lines and keeps
  the chain of numbers whole.

## Consequences

- Statements imported from a batch before this change may hold a notice statement as their last page; undoing
  that import and importing the batch again splits it correctly.
