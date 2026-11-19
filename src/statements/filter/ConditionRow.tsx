import { X } from "lucide-react";
import { useId } from "react";
import type { Account, LineCondition, MonthOption } from "../../api";
import { PopUpButton } from "../../components/menu";
import { useT } from "../../i18n";
import { AMOUNT_OPS, DATE_OPS, newCondition, withDateOp, type ConditionField } from "./conditions";

interface Props {
  condition: LineCondition;
  fields: ConditionField[];
  accounts: Account[];
  months: MonthOption[];
  onChange: (condition: LineCondition) => void;
  onRemove: () => void;
}

/** One condition as field, operator and value, with its remove button; every change applies at once. */
export function ConditionRow({ condition, fields, accounts, months, onChange, onRemove }: Props) {
  const id = useId();
  const text = useT().pages.account.filter;
  return (
    <div className="condition-row">
      <PopUpButton
        id={`${id}-field`}
        aria-label={text.field}
        className="condition-row__field"
        value={condition.field}
        options={fields.map((f) => ({ value: f, label: text.fields[f] }))}
        onChange={(field) => onChange(newCondition(field))}
      />
      <Operator condition={condition} onChange={onChange} />
      <div className="condition-row__value">
        <Value condition={condition} accounts={accounts} months={months} onChange={onChange} />
      </div>
      <button type="button" className="icon-btn icon-btn--tiny condition-row__remove" aria-label={text.remove} onClick={onRemove}>
        <X size={13} />
      </button>
    </div>
  );
}

function Operator({ condition, onChange }: { condition: LineCondition; onChange: (c: LineCondition) => void }) {
  const text = useT().pages.account.filter;
  if (condition.field === "amount")
    return <PopUpButton aria-label={text.operator} className="condition-row__op" value={condition.op} options={AMOUNT_OPS.map((op) => ({ value: op, label: text.amountOps[op] }))} onChange={(op) => onChange({ ...condition, op })} />;
  if (condition.field === "date")
    return <PopUpButton aria-label={text.operator} className="condition-row__op" value={condition.op} options={DATE_OPS.map((op) => ({ value: op, label: text.dateOps[op] }))} onChange={(op) => onChange(withDateOp(condition, op))} />;
  // Text and accounts have one way to match; the slot keeps the values in line.
  return <span className="condition-row__op" />;
}

function Value({ condition, accounts, months, onChange }: { condition: LineCondition; accounts: Account[]; months: MonthOption[]; onChange: (c: LineCondition) => void }) {
  const text = useT().pages.account.filter;
  switch (condition.field) {
    case "description":
      return <input className="condition-row__input" aria-label={text.fields.description} placeholder={text.textPlaceholder} value={condition.text} onChange={(e) => onChange({ ...condition, text: e.target.value })} />;
    case "amount":
      return <input className="condition-row__input condition-row__input--number" aria-label={text.fields.amount} inputMode="decimal" placeholder="0.00" value={condition.value} onChange={(e) => onChange({ ...condition, value: e.target.value })} />;
    case "account":
      return (
        <div className="condition-row__accounts" role="group" aria-label={text.chooseAccounts}>
          {accounts.map((a) => (
            <label key={a.id} className="condition-row__check">
              <input
                type="checkbox"
                checked={condition.ids.includes(a.id)}
                onChange={(e) => onChange({ ...condition, ids: e.target.checked ? [...condition.ids, a.id] : condition.ids.filter((x) => x !== a.id) })}
              />
              {a.name}
            </label>
          ))}
        </div>
      );
    case "date":
      if (condition.op === "lastDays")
        return (
          <span className="condition-row__days">
            <input className="condition-row__input condition-row__input--days" aria-label={text.days} inputMode="numeric" value={condition.value} onChange={(e) => onChange({ ...condition, value: e.target.value })} />
            <span className="add-doc__hint">{text.days}</span>
          </span>
        );
      if (condition.op === "inMonth")
        return (
          <PopUpButton
            aria-label={text.chooseMonth}
            value={condition.value}
            options={[{ value: "", label: text.chooseMonth }, ...months.map((m) => ({ value: m.value, label: m.label }))]}
            onChange={(value) => onChange({ ...condition, value })}
          />
        );
      return <input type="date" className="condition-row__input" aria-label={text.fields.date} value={condition.value} onChange={(e) => onChange({ ...condition, value: e.target.value })} />;
  }
}
