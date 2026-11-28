import { useEffect, useId, useState } from "react";
import { api, toAppError, type BundleContents, type BundleParts } from "../api";
import { Modal } from "../components/Modal";
import { useStore } from "../state/store";
import { showError } from "../lib/undoToast";
import { useT } from "../i18n";

/** Export Tax Year: the German report, optionally followed by the receipts with the L16, the other documents set
 *  for the year and the year's notes; Other documents and Notes are offered only when the year has some. */
export function ExportSheet({ year, onClose }: { year: number; onClose: () => void }) {
  const titleId = useId();
  const [parts, setParts] = useState<BundleParts>({ receipts: false, others: false, notes: false });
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
      .yearExport(year, parts)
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
  const choices: { key: keyof BundleParts | "summary"; title: string; hint: string }[] = [
    { key: "summary", title: text.summary, hint: text.summaryHint },
    { key: "receipts", title: text.receipts, hint: contents ? text.receiptsHint(contents) : "" },
    ...(contents && contents.others > 0 ? [{ key: "others" as const, title: text.others, hint: text.othersHint(contents) }] : []),
    ...(contents?.notes ? [{ key: "notes" as const, title: text.notes, hint: text.notesHint }] : []),
  ];
  return (
    <Modal labelledBy={titleId} className="sheet--narrow" onClose={onClose}>
      <h2 id={titleId}>{text.title(year)}</h2>
      <p>{text.text}</p>
      <div className="export-choices" role="group" aria-label={text.what}>
        {choices.map((c) => {
          const on = c.key === "summary" || parts[c.key];
          return (
            <label key={c.key} className={on ? "choice choice--on" : "choice"}>
              <input
                type="checkbox"
                checked={on}
                disabled={c.key === "summary"}
                onChange={(e) => {
                  if (c.key !== "summary") setParts((p) => ({ ...p, [c.key]: e.target.checked }));
                }}
              />
              <span className="choice__text">
                <b>{c.title}</b>
                <span className="add-doc__hint">{c.hint}</span>
              </span>
            </label>
          );
        })}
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
