# 0106. Every exported page names the owner and its place in the PDF

## Status

Accepted (2026-12-03). Hamster's own. Refines ADR 0086 and ADR 0101. Its line on bundled documents and the "16/23" form superseded by 0110.

## Context

Only the cover named the owner, and each part of an export counted its own pages ("Seite 1 von 2" on the notes
at the end), while the detail table points to documents by their page in the whole PDF. A printed page that came
loose couldn't be put back, and on the phone the tax office also asked for the SV-Nummer.

## Decision

- Settings → Tax Rules keeps a third field, the SV-Nummer (`Settings.sv_number`), empty by default.
- The cover names the owner, then `Steuernummer … · SV-Nummer …` in one line; empty fields are left off.
- Every page of an export ends in the same mark at the bottom right: `Max Muster · Steuernr … · SV-Nr … · 16/23`,
  the page's number among all of the PDF's pages; without any owner field only `16/23`
  (`settings::ReportOwner`, `platform::pdf::page_mark`).
- The report's pages say "Arbeitnehmerveranlagung <year>" at the bottom left, the notes' pages "Notizen <year>";
  that a report is a draft stays on its first page only.
- Bundled documents carry the mark as an annotation on white, like their stamp: the bottom of a receipt rarely
  holds anything that matters, while its top left is where it is stapled.
- The snapshots a closing writes name no owner and count their own pages.

- Rejected: a header at the top left: covered by the staple and often by a letterhead.

## Consequences

- The numbers in the detail table and in the footers agree.
