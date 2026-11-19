# 0078. Nr. 001 covers from January 1

## Status

Accepted (2026-11-19). Hamster's own. Adds to 0074's covered days.

## Context

A statement runs from its first to its last booking. Without the previous year's statements imported, the days
from January 1 to a year's first booking showed as missing, although no statement can be missing there.

## Decision

- A year's Nr. 001 covers the days from January 1 of its number year: a statement is numbered in the year it
  ends, so no earlier statement ended in that year.
- December 31 gets no such rule: only the next year's Nr. 001, which already bridges the quiet days back to the
  year's last statement, shows that no statement of the old year is missing.

## Consequences

- Accounts with daily or monthly statements no longer show a gap on quiet first days of a year.
