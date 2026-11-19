# 0075. Waiting days are amber

## Status

Accepted (2026-11-19). Hamster's own. Supersedes the blue of 0074.

## Context

In 0074's day grid, blue (waiting) and green (done) read as two kinds of information; neither said "your turn".

## Decision

- Waiting days use the warning amber (`--warning`), the hue Hamster already gives things that need the owner
  (a missing statement's tag and note).
- The done greens stay closer to the lightest one: line count shows as small steps, not as a jump to a bright
  green.
- Month labels are centered over the week columns from their first day to the next month's.

## Consequences

- Amber in the grid always means an action; green and gray are information.
