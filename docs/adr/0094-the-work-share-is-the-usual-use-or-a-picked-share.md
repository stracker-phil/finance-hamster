# 0094. The work share is the item's usual use or a picked share

## Status

Accepted (2026-11-28). Hamster's own.

## Context

The Document page hid the work share behind "Partly private use…" even when the item's rule already made it
60 %, and under a typed share it still showed the item's private share ("from the item: 40 % private"). The
private share is a rule's input, not something the owner needs to read.

## Decision

- **The Document page** shows a switch "Usual use (60 % for work)" with the item's share. On, the document
  follows the item; off, a pop-up picks the share in steps of ten from 10 % to 100 % (an older value between
  them is listed too). Off stays off while picking. The document's stored `work_share` stays the only
  value; it is the item's usual use when it equals the item's share (`amounts::Estimate.default_share`).
- **Everywhere a share is only shown** it reads "60 % for work" (`amounts::work_share_text`): the
  estimate's formula (`€59.00 · 60 % for work`, none at 100 %), the Add sheet's summary and the tax year's
  document rows. No view names the private share.

- Rejected: a free number field (any value, mostly typos); hiding the share until asked.

## Consequences

- Settings → Tax rules still edits each item's `privateShare`, as the rules file names it.
