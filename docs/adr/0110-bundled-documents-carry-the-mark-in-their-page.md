# 0110. Every exported page names the owner and its place, drawn into the page

## Status

Accepted (2026-12-03). Hamster's own. Refines ADR 0091 and ADR 0101.
Changed 2026-12-03: bundled documents carry the mark drawn into their pages, as "3 von 9"; 0106 put it in an
annotation, as "16/23".

## Context

Only the cover named the owner, and each part of an export counted its own pages ("Seite 1 von 2" on the notes
at the end), while the detail table points to documents by their page in the whole PDF. A printed page that came
loose couldn't be put back, and on the phone the tax office also asked for the SV-Nummer.

## Decision

- Settings → Tax Rules keeps a third field, the SV-Nummer (`Settings.sv_number`), empty by default.
- The cover names the owner, then `Steuernummer … · SV-Nummer …` in one line; empty fields are left off.
- Every page of an export ends in the same mark at the bottom right, 8 mm from the edges: `Name · Steuernr … ·
  SV-Nr … · 3 von 9`, the page's number among all of the PDF's pages, the labels, the dots and `von 9` muted;
  without any owner field only the page (`settings::ReportOwner`, `platform::pdf::page_mark`).
- The report's pages say "Arbeitnehmerveranlagung <year>" at the bottom left, the notes' pages "Notizen <year>";
  that a report is a draft stays on its first page only. Their footer sits on the same baseline and edges as the
  appended documents' mark, 8 mm from the page's edges and without a rule, so the page number stays put while
  paging (changed 2026-12-18: it sat inside the report's margins above a rule).
- Each page of a bundled document is drawn again into a new one-page PDF with Core Graphics, its stamp and note
  included, and the mark is drawn into it as text (`platform/pdf/footer.rs`, `footed`). AppKit measures and
  draws the pieces alike, so the mark reads as on the report's pages. A page Core Graphics can't draw goes in as
  before, without the mark.
- The snapshots a closing writes name no owner and count their own pages.

- Rejected: a header at the top left: covered by the staple and often by a letterhead.
- Rejected: the mark as a free text annotation on white, like the stamp (0106, 2026-12-03): one colour only, and
  PDFKit draws several side by side wider than AppKit measures and drops leading spaces.

## Consequences

- The numbers in the detail table and in the footers agree.
- A bundled document's stamp and note are part of its pages, no longer annotations that can be moved or removed.
