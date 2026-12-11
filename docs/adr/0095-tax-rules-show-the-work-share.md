# 0095. The work share is the item's usual use or a picked share, shown everywhere as the work share

## Status

Accepted (2026-11-28). Hamster's own.
Changed 2026-11-28: Settings → Tax rules shows the work share too; 0094 left it editing the private share.

## Context

The Document page hid the work share behind "Partly private use…" even when the item's rule already made it
60 %, and under a typed share it still showed the item's private share ("from the item: 40 % private"). The
private share is a rule's input, not something the owner needs to read; the owner reads "Beruflicher Anteil"
everywhere.

## Decision

- **The Document page** shows a switch "Usual use (60 % for work)" with the item's share. On, the document
  follows the item; off, a pop-up picks the share in steps of ten from 10 % to 100 % (an older value between
  them is listed too). Off stays off while picking. The document's stored `work_share` stays the only value; it
  is the item's usual use when it equals the item's share (`amounts::Estimate.default_share`).
- **Everywhere a share is only shown** it reads "60 % for work" (`amounts::work_share_text`): the estimate's
  formula (`€59.00 · 60 % for work`, none at 100 %), the Add sheet's summary and the tax year's document rows.
- **Settings → Tax rules** shows an item's `privateShare` as its work share ("Work share, preset for new
  documents": 60 % for a private share of 40 %). A typed work share is stored as `100 − share` in
  `privateShare` (`taxrules::edit::parse`); the rules file and its schema stay unchanged.
- No view names the private share.

- Rejected: a free number field (any value, mostly typos); hiding the share until asked.
- Rejected: Settings → Tax rules editing the private share as the rules file names it (0094, 2026-11-28): the
  only place left that spoke of the private share.

## Consequences

- The JSON editor and imported rules files still name `privateShare`; only the field view converts.
