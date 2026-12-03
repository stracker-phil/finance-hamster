# 0112. A profile can skip the home office question

## Status

Accepted (2026-12-03). Hamster's own. Refines ADR 0063 (home office days) and ADR 0109 (profile switches).

## Context

Every tax year asks for the home office days (`telearbeitstage`) and counts it as missing until answered. In a
job that can't be done from home, such as a dental assistant's, the question never applies, yet it keeps the
year from looking done.

## Decision

- Each profile has the setting `homeOffice` (`Settings.home_office`, on by default, the profile's half of the
  settings), shown as "Ask for home office days" in Settings → Tax Rules → Questions.
- Off, the tax year page leaves the question out, so it is never missing, and counts 0 days where nothing else
  gave a number: the €3 per day for digital equipment isn't subtracted, and home office furniture doesn't
  count in the estimate. Days an L16 or a typed answer gave still count.
- The year page reads the switch from the profile folder beside its database
  (`settings::asks_home_office`), so the page's callers (the page, closing, the report, Today, previews) agree
  without passing it along.

- Rejected: answering 0 in every year: it has to be repeated each year and reads as a fact the owner typed.

## Consequences

- The payslip form still has its home office field; it stays empty for such a profile.
