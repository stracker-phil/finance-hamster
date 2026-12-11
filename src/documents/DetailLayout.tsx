import type { ReactNode } from "react";
import type { PdfSource } from "../api";
import { PdfPreview } from "../components/PdfPreview";

/** Every kind of document opens alike (ADR 0056): its PDF over most of the page, its details in a sidebar on the
 *  right. `source` is null while there's no PDF; `empty` then takes its place. `fileTitle` (the stored path) shows on
 *  hover. A new `version` reloads the preview, for a PDF replaced under the same `source`. `banners` (a lock note)
 *  head the sidebar, never above the PDF, so the PDF's frame stays put while they come and go. */
export function DetailLayout({ source, version, empty, banners, label, fileTitle, children }: { source: PdfSource | null; version?: string; empty?: ReactNode; banners?: ReactNode; label: string; fileTitle?: string; children: ReactNode }) {
  return (
    <div className="detail">
      <div className="detail__body">
        <div className="detail__pdf" title={fileTitle}>{source ? <PdfPreview key={version} source={source} /> : <div className="detail__empty">{empty}</div>}</div>
        <aside className="detail__side scroller" aria-label={label}>
          {banners}
          {children}
        </aside>
      </div>
    </div>
  );
}
