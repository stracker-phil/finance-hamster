import type { DocumentView } from "../api";
import { useT } from "../i18n";
import { useStore } from "../state/store";
import { continueNextYear } from "./lifecycle";

/** A standing invoice's other years, and Continue into the next year. */
export function StandingInvoice({ doc }: { doc: DocumentView }) {
  const text = useT().documents.standing;
  const { nextYear, others } = doc.standing;
  if (nextYear === null && others.length === 0) return null;
  const open = (documentId: string) => useStore.getState().navigate({ page: "document", documentId, year: null });
  return (
    <div className="doc-form__standing">
      {others.length > 0 && (
        <p className="add-doc__hint">
          {text.years}{" "}
          {others.map((copy, index) => (
            <span key={copy.id}>
              {index > 0 && ", "}
              <button type="button" className="link-btn" onClick={() => open(copy.id)}>
                {copy.year}
              </button>
            </span>
          ))}
        </p>
      )}
      {nextYear !== null && (
        <button type="button" className="link-btn" onClick={() => void continueNextYear(doc.id, nextYear)}>
          {text.continue(nextYear)}
        </button>
      )}
    </div>
  );
}
