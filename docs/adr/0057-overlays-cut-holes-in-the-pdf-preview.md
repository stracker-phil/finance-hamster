# 0057. PDFs show in a native PDFView over the page; overlays cut holes in it

## Status

Accepted (2026-11-13). Hamster's own.
Changed 2026-11-16: popovers and floats cut holes in the preview instead of hiding it; 0037 hid it for every
overlay.

## Context

ADR 0018 first rendered PDF pages to images, so text in an invoice or statement could not be selected. The
owner copies amounts, dates and invoice numbers out of text-layer PDFs; typing them by hand is slower and
error-prone. The webview's CSP keeps frames and objects off (ADR 0017). A native view sits above the page, so
whatever the page draws over it must be dealt with; every save shows an undo toast for ten seconds, exactly
while the owner copies the next value.

## Decision

- The PDF preview is a native PDFKit `PDFView` (`PreviewView`, a subclass) that Rust adds to the main window's
  content view above the webview (`platform/pdf_view`, objc2, main thread). It offers text selection, copy,
  ⌘F search and zoom, as in Preview. The page renders an empty placeholder; a `ResizeObserver` reports its
  frame, and Rust keeps the view on it while scrolling, resizing or switching pages.
- The page asks for a document or statement by id (`pdf_view_show(id, frame)`, `pdf_view_hide()`); Rust opens
  only files it knows, read-only. The view never navigates, follows no links and runs no PDF JavaScript
  (link clicks are swallowed by its delegate).
- Each overlay says what it is in Burrow's overlay registry (`useOverlay(kind, ref)`; Burrow's own overlays
  register themselves): a **sheet** (modal, palette) hides the preview; a
  **popover** (menus, the filter's other matches, the bank-line picker) or a **float** (toasts, tooltips) is
  cut out of it.
- `usePdfCovers` reads the registry (`useOverlays`) and sends the overlays' boxes, grown by their shadow, with `pdf_view_cover` whenever one opens,
  closes, moves or changes size. Rust masks the view's layer so it draws nothing inside them
  (`CAShapeLayer`, even-odd fill), and the view hands clicks inside them to the webview below, so a toast's
  Undo still works. While a popover is open, every click on the preview goes to the page, so clicking beside a
  menu closes it as anywhere else.
- Thumbnails and the year summary keep rendering to PNG through PDFKit and the app URI scheme (ADR 0018).

- Rejected: the WebKit viewer in an `<iframe>` with a CSP exception for the app's own scheme: opens a hole in
  the policy, and its behavior inside WKWebView varies between macOS versions.
- Rejected: page images with an invisible text layer (pdf.js style): imprecise selection and the most code.
- Rejected: hiding the view for every overlay (`pdf_view_suspend`/`resume`, 0037): the PDF went blank after
  each typed value, on every tooltip and beside every menu.
- Rejected: moving toasts and tooltips away from the preview: menus would still blank it, and the toast's
  place would differ by page.
- Rejected: drawing toasts natively: a second toast implementation for one page type.

## Consequences

- Selecting and copying from PDFs works as in Preview; the CSP stays strict; the PDF stays readable while
  values are typed, undone, or a menu is open.
- The native view sits outside the DOM: `scripts/dev/e2e.sh` checks that sheets hide the preview and that menus
  and toasts leave it showing. Overlay hosts pass a ref to the element they draw; one with `display: contents`
  is measured by its children.
- The objc2 code is covered by `docs/adapting.md` → Platform-specific code.
