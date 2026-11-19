# 0073. ANV item and subscription are separate conditions

## Status

Accepted (2026-11-19). Hamster's own. Supersedes the "Counts as" condition of 0072.

## Context

0072's "Counts as" offered ANV items and subscriptions in one pop-up, told apart only by a prefix in each label.

## Decision

- Two conditions: "ANV-Konto" (an ANV item; a subscription that counts on it matches too) and "Gehört zu Abo" (a
  subscription), each with its own pop-up of plain names (`AccountLines.items`, `AccountLines.subscriptions`).
- The yes/no conditions read as statements about a line: "Hat keinen Beleg", "Ist nicht ignoriert".
- The popover is titled "Bedingungen", with the hint that the lines meeting all of them are shown (0070 called it
  "Show lines where").

## Consequences

- None beyond the field list growing by one.
