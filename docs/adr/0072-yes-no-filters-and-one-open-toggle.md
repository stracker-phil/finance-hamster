# 0072. More line conditions, and one toggle for the open lines

## Status

Accepted (2026-11-19). Hamster's own. Supersedes the show control of 0070.

## Context

0070 put a three-way control (All / Without ignored / Open) beside the Filter button. Hiding ignored lines is a
yes/no narrowing like the new "without receipt", and the conditions popover is where narrowings live; the one the
owner reaches for daily is the lines still waiting for a decision.

## Decision

- The header keeps one icon toggle beside the Filter button: only the lines waiting for a decision.
- The Filter popover gains:
  - Direction: incoming or outgoing.
  - Counts as: an ANV item (also through a subscription that counts on it) or a subscription, from the items and
    subscriptions there are.
  - Without receipt: ANV lines with no document linked.
  - Without ignored: leaves out ignored lines and transfers.
- Rust decides each line's facts once (`LineFacts`: status, item, subscription, whether a document is linked) and
  every condition reads them.

## Consequences

- The badge counts every condition, the yes/no ones included; the open toggle shows by its pressed state.
