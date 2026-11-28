# 0101. Every page of a bundled document is stamped

## Status

Accepted (2026-11-28). Hamster's own. Refines ADR 0098.

## Context

The bundle stamped only a document's first page. A twelve-page invoice then had eleven pages that no longer said
which receipt they belong to, once printed or pulled apart.

## Decision

- Every page of a bundled document carries its stamp (`B1 · KZ 169`) at the same place.
- A document of several pages also shows "2 von 12" small under the stamp; a one-page document doesn't.
- The note box stays on the first page.

## Consequences

- A loose page can be put back with its receipt.
