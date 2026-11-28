# 0099. The report's cover states only what to enter; one table lists rows and documents

## Status

Accepted (2026-11-28). Hamster's own. Supersedes the date line and VORLÄUFIG of 0088 and the "Anhang" index of
0086.

## Context

Everything on the cover should be what goes into FinanzOnline. The cover carried a header with the export date
and rules, a "Steuerjahr abgeschlossen" line, a VORLÄUFIG band and "Hinweise" from the rules' estimate notes
(ADR 0040), which read as doubts about whether the values are final. In a bundle, the Einzelaufstellung and the
"Anhang" index listed nearly the same receipts twice: once with amounts, once with their pages.

## Decision

- The cover has no header and no hints. One line above its footer says when and by which rules it was made and
  how final it is: "Exportiert am <day> · Regelwerk <version> · Steuerjahr abgeschlossen" or "… · Entwurf";
  a closing snapshot says "Abgeschlossen am <day> · Regelwerk <version>". Footers of an open year end in
  "Entwurf". The estimate notes stay in the app's FinanzOnline view.
- In a bundle, the Einzelaufstellung (`year/report/details.rs`) gets a "Seite" column with each receipt's first
  page, and ends in a group "Weitere Dokumente": the L16 and the other documents with their code, page and note.
  There is no separate index.

## Consequences

- A receipt behind several rows shows the same page on each.
- The report alone keeps its table without the Seite column.
