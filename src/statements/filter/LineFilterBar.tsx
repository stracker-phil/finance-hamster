import { ListFilter, ListTodo, Plus } from "lucide-react";
import { useRef, useState } from "react";
import { Popover } from "../../components/Popover";
import { useT } from "../../i18n";
import { useAccounts } from "../../queries/accounts";
import { useAccountLines } from "../../queries/statements";
import { useStore } from "../../state/store";
import { ConditionRow } from "./ConditionRow";
import { fieldsFor, newCondition } from "./conditions";

/** The Account page's filter (ADR 0070, ADR 0072): the toggle for only the lines waiting for a decision, and the
 *  Filter button with its conditions. The same filter holds on every account's list and on all accounts, for the
 *  rest of the session. */
export function LineFilterBar({ accountId }: { accountId: string | null }) {
  const lineFilter = useStore((s) => s.lineFilter);
  const setLineFilter = useStore((s) => s.setLineFilter);
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const text = useT().pages.account.filter;
  const count = lineFilter.conditions.length;
  return (
    <div className="line-filter">
      <button
        type="button"
        className="icon-btn header__toggle"
        aria-pressed={lineFilter.open}
        aria-label={text.onlyOpen}
        title={text.onlyOpen}
        onClick={() => setLineFilter({ ...lineFilter, open: !lineFilter.open })}
      >
        <ListTodo size={16} />
      </button>
      <div className="line-filter__anchor">
        <button
          ref={button}
          type="button"
          className={open ? "btn line-filter__button line-filter__button--open" : "btn line-filter__button"}
          aria-haspopup="dialog"
          aria-expanded={open}
          onClick={() => setOpen((o) => !o)}
        >
          <ListFilter size={14} />
          {text.button}
          {/* Always in its slot, so the button keeps its width as conditions come and go. */}
          <span className={count > 0 ? "line-filter__badge" : "line-filter__badge line-filter__badge--none"} aria-label={count > 0 ? text.count(count) : undefined}>
            {count}
          </span>
        </button>
        {open && <FilterPopover accountId={accountId} anchor={button} onClose={() => setOpen(false)} />}
      </div>
    </div>
  );
}

function FilterPopover({ accountId, anchor, onClose }: { accountId: string | null; anchor: React.RefObject<HTMLButtonElement | null>; onClose: () => void }) {
  const lineFilter = useStore((s) => s.lineFilter);
  const setLineFilter = useStore((s) => s.setLineFilter);
  const query = useStore((s) => s.filter);
  const { data: accounts = [] } = useAccounts();
  const { data } = useAccountLines(accountId, query, lineFilter);
  const text = useT().pages.account.filter;
  const fields = fieldsFor(accountId === null);
  const conditions = lineFilter.conditions;
  const setConditions = (next: typeof conditions) => setLineFilter({ ...lineFilter, conditions: next });
  return (
    <Popover label={text.title} anchor={anchor} onClose={onClose} className="filter-popover">
      <div className="filter-popover__title">{text.title}</div>
      <p className="add-doc__hint">{text.allMustHold}</p>
      <div className="filter-popover__body">
        {conditions.length === 0 && <p className="add-doc__hint">{text.none}</p>}
        {conditions.map((condition, i) => (
          <ConditionRow
            key={i}
            condition={condition}
            fields={fields}
            accounts={accounts}
            months={data?.months ?? []}
            items={data?.items ?? []}
            subscriptions={data?.subscriptions ?? []}
            onChange={(next) => setConditions(conditions.map((c, j) => (j === i ? next : c)))}
            onRemove={() => setConditions(conditions.filter((_, j) => j !== i))}
          />
        ))}
        <button type="button" className="link-btn filter-popover__add" onClick={() => setConditions([...conditions, newCondition("amount")])}>
          <Plus size={13} />
          {text.add}
        </button>
      </div>
      <div className="filter-popover__footer">
        <button type="button" className="link-btn" disabled={conditions.length === 0} onClick={() => setConditions([])}>
          {text.clear}
        </button>
        <button type="button" className="btn btn--small btn--primary" onClick={onClose}>
          {text.done}
        </button>
      </div>
    </Popover>
  );
}
