import { useId } from "react";
import { api, type PayslipEdit, type PayslipView } from "../api";
import { SavedInput } from "../components/SavedInput";
import { useT } from "../i18n";
import { CheckMark } from "./CheckMark";
import { FieldError, NoteField, useFieldSave } from "../lib/fieldSave";

function Field({ id, label, hint, error, children }: { id: string; label: string; hint: string; error?: string; children: React.ReactNode }) {
  return (
    <>
      <label htmlFor={id} className="payslip-form__label">
        {label}
        {hint && <span className="add-doc__hint">{hint}</span>}
      </label>
      <div>
        {children}
        <FieldError message={error} />
      </div>
    </>
  );
}

const FIELD_PATHS: Record<string, string> = { gross: "payslip.gross", social: "payslip.social", tax: "payslip.tax", net: "payslip.net", payout: "payslip.payout" };
const FIELDS = [...Object.values(FIELD_PATHS), "payslip.homeOfficeDays"];

/** A payslip's numbers as printed on it, in the payslip's order: the home office days among the pay lines first,
 *  then the amounts. Each field saves on its own as one undoable change. */
export function PayslipForm({ payslip }: { payslip: PayslipView }) {
  const id = useId();
  const { errors, save } = useFieldSave((change: PayslipEdit) => api.payslipEdit(payslip.id, change), FIELDS);
  const text = useT().payslips;
  return (
    <fieldset className="payslip-form" disabled={!payslip.open}>
      <h3 className="doc-form__heading">{payslip.heading}</h3>
      <div className="payslip-form__grid">
        <Field id={`${id}-days`} label={text.homeOfficeDays} hint={payslip.homeOfficeHint} error={errors["payslip.homeOfficeDays"]}>
          <SavedInput id={`${id}-days`} value={payslip.homeOfficeDays} inputMode="numeric" className="doc-form__money" onSave={(value) => save({ field: "homeOfficeDays", value })} />
        </Field>
        {payslip.amounts.map((field) => (
          <Field key={field.name} id={`${id}-${field.name}`} label={field.label} hint={field.hint} error={errors[FIELD_PATHS[field.name]]}>
            <div className="payslip-form__value">
              <SavedInput id={`${id}-${field.name}`} value={field.value} placeholder={field.placeholder} inputMode="decimal" className="doc-form__money" onSave={(value) => save({ field: "amount", name: field.name, value })} />
              <CheckMark check={field.check} note={field.checkNote} />
            </div>
          </Field>
        ))}
      </div>
      <h3 className="doc-form__heading">{text.note}</h3>
      <NoteField value={payslip.note} label={text.note} onSave={(value) => save({ field: "note", text: value })} />
    </fieldset>
  );
}
