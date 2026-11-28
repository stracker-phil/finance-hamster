import { PopUpButton } from "../components/menu";
import { useId, useState } from "react";
import { Link2, X } from "lucide-react";
import { api, type DocumentEdit, type DocumentView } from "../api";
import { SavedInput } from "../components/SavedInput";
import { FieldError, NoteField, useFieldSave } from "../lib/fieldSave";
import { DepreciationBlock } from "./DepreciationBlock";
import { StandingInvoice } from "./StandingInvoice";
import { DocumentState } from "./DocumentState";
import { LinePicker } from "./LinePicker";
import { useT } from "../i18n";

/** The fields that show their own errors. */
const FIELDS = ["payDate", "lines", "paid", "vendor", "item", "workShare", "usefulLife", "invoice"].map((f) => `document.${f}`);

/** The payment-first form of a draft: every field saves on its own as one undoable change. */
export function DocumentForm({ doc, onExclude }: { doc: DocumentView; onExclude: () => void }) {
  const id = useId();
  const { errors, save } = useFieldSave((change: DocumentEdit) => api.documentEdit(doc.id, change), FIELDS);
  const [picking, setPicking] = useState(false);
  const [moreOpen, setMoreOpen] = useState(doc.invoiceAmount !== null);
  const [shareOpen, setShareOpen] = useState(doc.workShare !== 100);
  const locked = doc.state !== "draft";
  const text = useT().documents.form;
  return (
    <div className="doc-form">
      <DocumentState doc={doc} />
      <fieldset className="doc-form__fields" disabled={locked}>
        <h3 className="doc-form__heading">{text.payment}</h3>
        <div className="doc-form__grid">
          <label htmlFor={`${id}-date`} className="doc-form__key">
            {text.date}
          </label>
          <div>
            <div className="doc-form__row">
              <SavedInput id={`${id}-date`} type="date" className="doc-form__date" value={doc.payDate ?? ""} onSave={(text) => save({ field: "payDate", value: text || null })} />
              {doc.year && <span className="add-doc__hint">{text.taxYear(doc.year)}</span>}
            </div>
            <FieldError message={errors["document.payDate"]} />
          </div>

          <span>{text.bankLine}</span>
          <div className="doc-form__picker">
            <button type="button" className="btn btn--small" onClick={() => setPicking(true)}>
              <Link2 size={13} /> {doc.lines.length === 0 ? text.linkLine : text.linkAnother}
            </button>
            {picking && (
              <LinePicker
                documentId={doc.id}
                year={doc.year}
                linked={doc.lines.map((line) => line.id)}
                onClose={() => setPicking(false)}
                onToggle={(line, link) => save(link ? { field: "link", line } : { field: "unlink", line })}
              />
            )}
            <FieldError message={errors["document.lines"]} />
          </div>
          {doc.lines.length > 0 && (
            <ul className="doc-lines" aria-label={text.bankLine}>
              {doc.lines.map((line) => (
                <li key={line.id} className="doc-lines__row" title={`${line.title} · ${line.detail}`}>
                  <span className="doc-lines__day">{line.day}</span>
                  <span className="doc-lines__title">{line.title}</span>
                  <span className="doc-lines__amount">{line.amount}</span>
                  <button type="button" className="icon-btn" aria-label={text.unlink(line.title)} onClick={() => save({ field: "unlink", line: line.id })}>
                    <X size={13} />
                  </button>
                </li>
              ))}
            </ul>
          )}

          <label htmlFor={`${id}-paid`}>{text.paid}</label>
          <div>
            {doc.paidFromLines ? (
              <div className="doc-form__row">
                <span className="doc-form__amount">{doc.paid}</span>
                <span className="add-doc__hint">{text.fromLines(doc.lines.length)}</span>
              </div>
            ) : (
              <SavedInput id={`${id}-paid`} value={doc.paidText ?? ""} placeholder={doc.paidPlaceholder} inputMode="decimal" className="doc-form__money" onSave={(text) => save({ field: "paid", value: text || null })} />
            )}
            <FieldError message={errors["document.paid"]} />
          </div>
        </div>

        <h3 className="doc-form__heading">{text.classification}</h3>
        <div className="doc-form__grid">
          <label htmlFor={`${id}-vendor`}>{text.vendor}</label>
          <div>
            <SavedInput id={`${id}-vendor`} value={doc.vendor ?? ""} list={`${id}-vendors`} placeholder={text.vendorPlaceholder} onSave={(name) => save({ field: "vendor", name })} />
            <datalist id={`${id}-vendors`}>
              {doc.vendors.map((v) => (
                <option key={v.name} value={v.name}>
                  {v.detail}
                </option>
              ))}
            </datalist>
            <FieldError message={errors["document.vendor"]} />
          </div>

          <label htmlFor={`${id}-item`}>{text.item}</label>
          <div>
            <PopUpButton
              id={`${id}-item`}
              value={doc.itemKey ?? ""}
              disabled={locked || doc.items.length === 0}
              options={[{ value: "", label: doc.items.length > 0 ? text.chooseItem : text.noItems }, ...doc.items.map((i) => ({ value: i.key, label: i.label }))]}
              onChange={(key) => save({ field: "item", key: key || null })}
            />
            <FieldError message={errors["document.item"]} />
          </div>
        </div>

        {doc.estimate && (
          <div className="anv-result">
            <div className="add-doc__hint">{doc.year ? text.countsIn(doc.year) : text.countsAs}</div>
            <div className="anv-result__figure">
              <span className="anv-result__amount">{doc.estimate.anv}</span>
              <span className="add-doc__hint">{doc.estimate.formula}</span>
            </div>
            {shareOpen ? (
              <div className="anv-result__share">
                <label htmlFor={`${id}-share`}>{text.workShare}</label>
                <span className="anv-result__percent">
                  <SavedInput id={`${id}-share`} value={String(doc.workShare)} inputMode="numeric" className="anv-result__input" onSave={(text) => save({ field: "workShare", value: text })} />
                  <span className="add-doc__hint">%</span>
                </span>
                {/* An error takes the hint's place, so nothing below moves. */}
                {errors["document.workShare"] ? (
                  <span className="form-field__error anv-result__wide" role="alert">
                    {errors["document.workShare"]}
                  </span>
                ) : (
                  doc.estimate.shareHint && <span className="add-doc__hint anv-result__wide">{doc.estimate.shareHint}</span>
                )}
              </div>
            ) : (
              <button type="button" className="link-btn anv-result__more" onClick={() => setShareOpen(true)}>
                {text.partlyPrivate}
              </button>
            )}
          </div>
        )}
        {doc.estimate?.gwg && !doc.depreciation && <div className="add-doc__hint add-doc__gwg">{doc.estimate.gwg}</div>}

        {doc.depreciation && <DepreciationBlock depreciation={doc.depreciation} disabled={locked} onYears={(years) => save({ field: "usefulLife", years })} />}
        <FieldError message={errors["document.usefulLife"]} />

        <h3 className="doc-form__heading">{text.note}</h3>
        <NoteField value={doc.note} label={text.note} onSave={(note) => save({ field: "note", text: note })} />

        <button type="button" className="link-btn doc-form__more" aria-expanded={moreOpen} onClick={() => setMoreOpen((open) => !open)}>
          {text.more}
        </button>
        {moreOpen && (
          <div className="doc-form__row doc-form__invoice">
            <label htmlFor={`${id}-invoice`} className="add-doc__hint">
              {text.invoiceAmount}
            </label>
            <SavedInput id={`${id}-invoice`} value={doc.invoiceAmount ?? ""} inputMode="decimal" className="doc-form__money" onSave={(text) => save({ field: "invoice", amount: text || null, currency: doc.invoiceCurrency })} />
            <SavedInput id={`${id}-currency`} aria-label={text.currency} value={doc.invoiceCurrency} className="doc-form__currency" onSave={(currency) => save({ field: "invoice", amount: doc.invoiceAmount, currency })} />
            <span className="add-doc__hint">{text.optional}</span>
            <FieldError message={errors["document.invoice"]} />
          </div>
        )}
      </fieldset>
      {doc.state !== "excluded" && <StandingInvoice doc={doc} />}
      {doc.state !== "excluded" && (
        <div className="doc-form__exclude">
          <button type="button" className="link-btn" onClick={onExclude}>
            {text.exclude}
          </button>
        </div>
      )}
    </div>
  );
}
