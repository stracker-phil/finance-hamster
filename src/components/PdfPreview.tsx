import { useEffect, useRef, useState } from "react";
import { api, type Frame, type PdfSource } from "../api";
import { useT } from "../i18n";

/** The box inside the placeholder's border, so the native view leaves the rounded border showing. */
function frameOf(element: HTMLElement): Frame {
  const r = element.getBoundingClientRect();
  return { x: r.left + element.clientLeft, y: r.top + element.clientTop, width: element.clientWidth, height: element.clientHeight };
}

/** The place the native PDF preview shows in (ADR 0037): Rust lays a PDFView over this box and moves it along
 *  while the page scrolls or resizes. A missing or unreadable PDF shows a note instead. */
export function PdfPreview({ source }: { source: PdfSource }) {
  const ref = useRef<HTMLDivElement>(null);
  const [failed, setFailed] = useState(false);
  const text = useT().components;
  const { kind, id } = source;
  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    // A show answered after the page moved on must not place the view again.
    let cancelled = false;
    let shown = false;
    let pending = 0;
    const report = () => {
      cancelAnimationFrame(pending);
      pending = requestAnimationFrame(() => {
        if (shown && !cancelled && element.isConnected) void api.pdfViewMove(frameOf(element)).catch(() => {});
      });
    };
    setFailed(false);
    api
      .pdfViewPrepare({ kind, id })
      .then((token) => (cancelled ? undefined : api.pdfViewShow(token, frameOf(element))))
      .then(() => {
        if (cancelled) return;
        shown = true;
        report();
      })
      .catch(() => {
        if (!cancelled) setFailed(true);
      });
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(report);
    observer?.observe(element);
    window.addEventListener("resize", report);
    document.addEventListener("scroll", report, true);
    return () => {
      cancelled = true;
      cancelAnimationFrame(pending);
      observer?.disconnect();
      window.removeEventListener("resize", report);
      document.removeEventListener("scroll", report, true);
      void api.pdfViewHide().catch(() => {});
    };
  }, [kind, id]);
  return (
    <div ref={ref} className="pdf-preview" data-pdf-preview>
      {failed && <div className="pdf-preview__error">{text.pdfFailed}</div>}
    </div>
  );
}
