# 0090. Lines before the first tax year stay out of the lists

## Status

Accepted (2026-11-24). Hamster's own. Extends 0059 and 0084.

## Context

A statement often reaches back past the first tax year the owner works on, for example a December statement
before the first January. Its older lines then waited in Review, counted on every badge and showed on the
Account page, so a review mixed in a year nobody files. Review also showed the day without its year, which
made such lines hard to tell apart.

## Decision

- `taxyears::TrackedFrom` is 1 January of the earliest tax year. Lines before it stay stored, but Review, the
  waiting counts, the Account page, the Accounts page's year stepper and search leave them out. Without any tax
  year every line counts.
- Years after the newest tax year still count: the calendar can reach a year before the app has its rules.
- Review shows each line's date with its year.
- Review started from a filtered Account page reviews only the lines that page listed: the route carries the
  filter text and the line filter as `batch`, and `review::Scope` applies them the way `account_lines` does.
  Show All drops the batch; the done state offers the rest.

## Consequences

- Statements keep every line they hold. A year that gets a tax year row later brings its lines back.
- A filtered batch is a snapshot of the filter when Review started; changing the Account page's filter later
  doesn't change it.
