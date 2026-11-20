import { useEffect, useId, useState } from "react";
import { api, toAppError, type BundleContents } from "../api";
import { Modal } from "../components/Modal";
import { useStore } from "../state/store";
import { showError } from "../lib/undoToast";
import { useT } from "../i18n";

/** Export Tax Year: the German report alone, or with every receipt, the L16 and the documents set for the year. */
export function ExportSheet({ year, onClose }: { year: number; onClose: () => void }) {
  const titleId = useId();
  const group = useId();
  const [documents, setDocuments] = useState(false);
  const [contents, setContents] = useState<BundleContents | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const text = useT().year.export;
  useEffect(() => {
    api.yearExportContents(year).then(setContents).catch(showError);
  }, [year]);
  const run = () => {
    setBusy(true);
    setError(null);
    api
      .yearExport(year, documents)
      .then((saved) => {
        if (!saved) return setBusy(false);
        useStore.getState().showToast("success", text.done(year));
        onClose();
      })
      .catch((e: unknown) => {
        setError(toAppError(e).message);
        setBusy(false);
      });
  };
  const choices = [
    { value: false, title: text.summary, hint: text.summaryHint },
    { value: true, title: text.withDocuments, hint: contents ? text.withDocumentsHint(contents) : "" },
  ];
  return (
    <Modal labelledBy={titleId} className="sheet--narrow" onClose={onClose}>
      <h2 id={titleId}>{text.title(year)}</h2>
      <p>{text.text}</p>
      <div className="export-choices" role="radiogroup" aria-label={text.what}>
        {choices.map((c) => (
          <label key={String(c.value)} className={documents === c.value ? "choice choice--on" : "choice"}>
            <input type="radio" name={group} checked={documents === c.value} onChange={() => setDocuments(c.value)} />
            <span className="choice__text">
              <b>{c.title}</b>
              <span className="add-doc__hint">{c.hint}</span>
            </span>
          </label>
        ))}
      </div>
      <div className="form-field__error" role={error ? "alert" : undefined}>
        {error ?? ""}
      </div>
      <div className="actions">
        <button type="button" className="btn" onClick={onClose}>
          {text.cancel}
        </button>
        <button type="button" className="btn btn--primary" disabled={busy} onClick={run}>
          {text.export}
        </button>
      </div>
    </Modal>
  );
}
