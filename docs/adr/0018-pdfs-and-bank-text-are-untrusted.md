# 0018. PDFs and bank text are untrusted content

## Status

Accepted (2026-11-13). Inherited from the family catalog (app-blueprint: `untrusted-content`); reference implementation: Taskboard ADR 0042.
Changed 2026-11-13: the document preview is a native `PDFView` (ADR 0057); page images remain for thumbnails.

## Context

Invoices and statements come from outside. Their text ends up in the UI, and the document page previews the PDF.

## Decision

- Bank text and PDF text are plain text in Rust and rendered as text, never HTML.
- A PDF is never embedded in the webview (frames and objects stay off). The preview is a native `PDFView` over the page (ADR 0057). Thumbnails and the year summary are rendered to PNG by Rust with PDFKit and served through an app URI scheme (`register_asynchronous_uri_scheme_protocol`) that answers only for document and statement ids it knows; never base64 over IPC.
- The webview sends ids, never paths.

- Rejected: `<embed>`/`<iframe>` with the WebKit PDF viewer: needs frames or objects in the CSP.
- Rejected: pdf.js in the page: a large dependency that parses untrusted files in the webview.
- Rejected: page images as the preview: text could not be selected (ADR 0057).

## Consequences

- Untrusted files are parsed only by PDFKit in the app process, never in the webview.
