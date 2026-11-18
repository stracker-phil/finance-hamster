import { Check, Lock } from "lucide-react";
import type { DocumentView } from "../api";
import { useT } from "../i18n";
import { runStep, unlock } from "./lifecycle";

/** The document's state and the one step it offers, at the sidebar's top: Finish on a draft, Unlock… once finished,
 *  Restore once excluded. The button keeps its slot through every step, so the PDF and the clicked spot stay put. */
export function DocumentState({ doc }: { doc: DocumentView }) {
  const form = useT().documents.form;
  const page = useT().pages.document;
  const missing = doc.missing.join(", ");
  if (doc.state === "excluded") {
    return (
      <div className="doc-form__top" role="status">
        <div className="doc-form__status">{page.excluded(doc.excludedOn ?? "", doc.excludeReason)}</div>
        <button type="button" className="btn" onClick={() => void runStep(doc.id, { kind: "restore" })}>
          {page.restore}
        </button>
      </div>
    );
  }
  if (doc.state === "finished") {
    return (
      <div className="doc-form__top" role="status">
        <div className="doc-form__status">
          <Lock size={12} className="doc-form__lock" /> {page.finished(doc.finishedOn ?? "")}
        </div>
        <button type="button" className="btn" onClick={() => void unlock(doc.id)}>
          {page.unlock}
        </button>
      </div>
    );
  }
  return (
    <div className="doc-form__top">
      <div className="doc-form__status">{doc.missing.length === 0 ? form.complete : form.missing(missing)}</div>
      <button type="button" className="btn btn--primary" disabled={doc.missing.length > 0} title={doc.missing.length > 0 ? form.setFirst(missing) : undefined} onClick={() => void runStep(doc.id, { kind: "finish" })}>
        <Check size={14} strokeWidth={2.4} /> {form.finish}
      </button>
    </div>
  );
}
