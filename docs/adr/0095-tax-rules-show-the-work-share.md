# 0095. Tax rules show the work share

## Status

Accepted (2026-11-28). Hamster's own. Amends 0094 (its consequence for Settings → Tax rules).

## Context

0094 made every view name the work share but left Settings → Tax rules editing each item's private share,
as the rules file names it. The owner reads "Beruflicher Anteil" everywhere else.

## Decision

- Settings → Tax rules shows an item's `privateShare` as its work share ("Work share, preset for new
  documents": 60 % for a private share of 40 %). A typed work share is stored as `100 − share` in
  `privateShare` (`taxrules::edit::parse`); the rules file and its schema stay unchanged.

## Consequences

- The JSON editor and imported rules files still name `privateShare`; only the field view converts.
