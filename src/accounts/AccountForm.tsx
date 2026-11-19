import { useId, useState, type FormEvent } from "react";
import { api, toAppError, type Account } from "../api";
import { useT } from "../i18n";

export interface AccountValues {
  name: string;
  bank: string;
  iban: string;
  own: boolean;
  statementName: string;
  openedOn: string;
  closedOn: string;
}

const EMPTY: AccountValues = {
  name: "",
  bank: "",
  iban: "",
  own: true,
  statementName: "",
  openedOn: "",
  closedOn: "",
};

const valuesOf = (account: Account): AccountValues => ({
  name: account.name,
  bank: account.bank,
  iban: account.ibanMasked,
  own: account.own,
  statementName: account.statementName ?? "",
  openedOn: account.openedOn ?? "",
  closedOn: account.closedOn ?? "",
});

type TextKey = Exclude<keyof AccountValues, "own">;

interface Props {
  /** The account to edit; absent for a new one. Its IBAN can't change. */
  account?: Account;
  submitLabel: string;
  /** Shows a Cancel button before the submit button. */
  onCancel?: () => void;
  onSaved: (name: string) => void;
}

/** Adds or edits an account; field errors from Rust show under their field. */
export function AccountForm({ account, submitLabel, onCancel, onSaved }: Props) {
  const id = useId();
  const text = useT().statements.account;
  const cancel = useT().components.cancel;
  const [values, setValues] = useState<AccountValues>(account ? valuesOf(account) : EMPTY);
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const set = (patch: Partial<AccountValues>) => setValues((v) => ({ ...v, ...patch }));

  const submit = (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    const fields = {
      name: values.name,
      bank: values.bank,
      own: values.own,
      statementName: values.statementName.trim() || null,
      openedOn: values.openedOn || null,
      closedOn: values.closedOn || null,
    };
    const save = account ? api.editAccount(account.id, fields) : api.addAccount({ ...fields, iban: values.iban });
    save
      .then(() => onSaved(values.name.trim()))
      .catch((err: unknown) => {
        const error = toAppError(err);
        setErrors(error.field ? { [error.field.path]: error.field.message } : { form: error.message });
      })
      .finally(() => setBusy(false));
  };

  const field = (key: TextKey, label: string, props: { placeholder?: string; disabled?: boolean; autoFocus?: boolean; hint?: string; type?: "date" }) => {
    const error = errors[`account.${key}`];
    return (
      <div className="form-field">
        <label htmlFor={`${id}-${key}`}>{label}</label>
        <input
          id={`${id}-${key}`}
          type={props.type}
          className="field"
          value={values[key]}
          aria-invalid={!!error}
          aria-describedby={error ? `${id}-${key}-error` : undefined}
          onChange={(e) => set({ [key]: e.target.value })}
          placeholder={props.placeholder}
          disabled={props.disabled}
          autoFocus={props.autoFocus}
        />
        {props.hint && !error && <div className="form-check__desc">{props.hint}</div>}
        <div id={`${id}-${key}-error`} className="form-field__error" role={error ? "alert" : undefined}>
          {error ?? ""}
        </div>
      </div>
    );
  };

  return (
    <form className="account-form" onSubmit={submit}>
      {field("name", text.name, { placeholder: text.namePlaceholder, autoFocus: true })}
      {field("bank", text.bank, { placeholder: text.bankPlaceholder })}
      {field("iban", text.iban, { placeholder: "AT00 0000 0000 0000 0000", disabled: !!account })}
      <label className="form-check">
        <input type="checkbox" className="switch" role="switch" checked={values.own} onChange={(e) => set({ own: e.target.checked })} />
        <span>
          {text.own}
          <span className="form-check__desc">{text.ownDescription}</span>
        </span>
      </label>
      {field("statementName", text.statementName, {
        placeholder: text.statementNamePlaceholder,
        disabled: !values.own,
        hint: text.statementNameHint,
      })}
      <div className="account-form__span">
        {field("openedOn", text.openedOn, { type: "date" })}
        {field("closedOn", text.closedOn, { type: "date" })}
      </div>
      <div className="form-check__desc account-form__span-hint">{text.spanHint}</div>
      <div className="form-field__error" role={errors.form ? "alert" : undefined}>
        {errors.form ?? ""}
      </div>
      <div className="actions">
        {onCancel && (
          <button type="button" className="btn" onClick={onCancel}>
            {cancel}
          </button>
        )}
        <button type="submit" className="btn btn--primary" disabled={busy || !values.name.trim() || (!account && !values.iban.trim())}>
          {submitLabel}
        </button>
      </div>
    </form>
  );
}
