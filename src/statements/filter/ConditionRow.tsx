import { X } from "lucide-react";
import { useId } from "react";
import type { Account, FilterChoice, LineCondition } from "../../api";
import { PopUpButton } from "../../components/menu";
import { useT } from "../../i18n";
import { AMOUNT_OPS, DATE_OPS, DIRECTIONS, newCondition, withDateOp, type ConditionField } from "./conditions";

interface Props {
  condition: LineCondition;
  fields: ConditionField[];
  accounts: Account[];
  months: FilterChoice[];
  items: FilterChoice[];
  subscriptions: FilterChoice[];
  onChange: (condition: LineCondition) => void;
  onRemove: () => void;
}

/** One condition as field, operator and value, with its remove button; every change applies at once. */
export function ConditionRow({ condition, fields, accounts, months, items, subscriptions, onChange, onRemove }: Props) {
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
      <div className={hasOperator(condition) ? "condition-row__value" : "condition-row__value condition-row__value--wide"}>
        <Value condition={condition} accounts={accounts} months={months} items={items} subscriptions={subscriptions} onChange={onChange} />
      </div>
      <button type="button" className="icon-btn icon-btn--tiny condition-row__remove" aria-label={text.remove} onClick={onRemove}>
        <X size={13} />
      </button>
    </div>
  );
}

const hasOperator = (condition: LineCondition) => condition.field === "amount" || condition.field === "date";

function Operator({ condition, onChange }: { condition: LineCondition; onChange: (c: LineCondition) => void }) {
  const text = useT().pages.account.filter;
  if (condition.field === "amount")
    return <PopUpButton aria-label={text.operator} className="condition-row__op" value={condition.op} options={AMOUNT_OPS.map((op) => ({ value: op, label: text.amountOps[op] }))} onChange={(op) => onChange({ ...condition, op })} />;
  if (condition.field === "date")
    return <PopUpButton aria-label={text.operator} className="condition-row__op" value={condition.op} options={DATE_OPS.map((op) => ({ value: op, label: text.dateOps[op] }))} onChange={(op) => onChange(withDateOp(condition, op))} />;
  // The other fields have one way to match; their value takes the operator's column.
  return null;
}

function Value({ condition, accounts, months, items, subscriptions, onChange }: { condition: LineCondition; accounts: Account[]; months: FilterChoice[]; items: FilterChoice[]; subscriptions: FilterChoice[]; onChange: (c: LineCondition) => void }) {
  const text = useT().pages.account.filter;
  switch (condition.field) {
    case "direction":
      return <PopUpButton aria-label={text.fields.direction} value={condition.value} options={DIRECTIONS.map((d) => ({ value: d, label: text.directions[d] }))} onChange={(value) => onChange({ ...condition, value })} />;
    case "anvItem":
    case "subscription": {
      const [choices, prompt] = condition.field === "anvItem" ? [items, text.chooseItem] : [subscriptions, text.chooseSubscription];
      return (
        <PopUpButton
          aria-label={text.fields[condition.field]}
          className="condition-row__choice"
          value={condition.value}
          options={[{ value: "", label: prompt }, ...choices.map((c) => ({ value: c.value, label: c.label }))]}
          onChange={(value) => onChange({ ...condition, value })}
        />
      );
    }
    case "noReceipt":
    case "notIgnored":
      return null;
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
