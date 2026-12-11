import { ChevronRight } from "lucide-react";
import { useOptionDigits } from "../commands/pageKeys";
import { createContext, useContext, useEffect, useId, useRef, type ReactNode } from "react";

/** The row Settings opens at; a new object per request, so asking again reveals it again. */
export const RevealTarget = createContext<{ id: string } | undefined>(undefined);

/** Opens a Settings page, row or detail by id. */
export const SettingsOpen = createContext<(id: string) => void>(() => {});

/** Scrolls to and washes the element whose `anchor` the open request names. */
function useReveal<E extends HTMLElement>(anchor: string | undefined) {
  const target = useContext(RevealTarget);
  const ref = useRef<E>(null);
  useEffect(() => {
    const element = ref.current;
    if (!anchor || target?.id !== anchor || !element) return;
    element.scrollIntoView?.({ block: "start" });
    element.classList.remove("flash");
    void element.offsetWidth;
    element.classList.add("flash");
  }, [anchor, target]);
  return ref;
}

/** An inset group with its heading above it. */
export function Group({ title, anchor, children }: { title?: string; anchor?: string; children: ReactNode }) {
  const ref = useReveal<HTMLElement>(anchor);
  return (
    <section ref={ref} className="settings-group" aria-label={title}>
      {title && <h3>{title}</h3>}
      <div className="settings-card">{children}</div>
    </section>
  );
}

interface RowProps {
  label: ReactNode;
  description?: ReactNode;
  anchor?: string;
  htmlFor?: string;
  children?: ReactNode;
}

/** One row: label and description on the left, the control (a value, a button, a switch) on the right. */
export function Row({ label, description, anchor, htmlFor, children }: RowProps) {
  const ref = useReveal<HTMLDivElement>(anchor);
  return (
    <div ref={ref} className="settings-row">
      <div className="settings-row__text">
        {htmlFor ? <label htmlFor={htmlFor}>{label}</label> : <div>{label}</div>}
        {description && <div className="settings-row__desc">{description}</div>}
      </div>
      {children !== undefined && <div className="settings-row__control">{children}</div>}
    </div>
  );
}

/** A row that opens a page one level down (`target`, `<page id>/<detail id>`), marked by a chevron. */
export function DrillRow({ label, description, anchor, target }: { label: string; description?: ReactNode; anchor?: string; target: string }) {
  const ref = useReveal<HTMLButtonElement>(anchor);
  const open = useContext(SettingsOpen);
  return (
    <button ref={ref} type="button" className="settings-row settings-row--drill" onClick={() => open(target)}>
      <span className="settings-row__text">
        <span>{label}</span>
        {description && <span className="settings-row__desc">{description}</span>}
      </span>
      <ChevronRight className="settings-row__chevron" size={15} aria-hidden="true" />
    </button>
  );
}

/** A row whose control is a switch; its state shows by color only, so it keeps its size. */
export function Switch({ label, description, anchor, checked, disabled = false, onChange }: { label: string; description?: ReactNode; anchor?: string; checked: boolean; disabled?: boolean; onChange: (on: boolean) => void }) {
  const id = useId();
  return (
    <Row label={label} description={description} anchor={anchor} htmlFor={id}>
      <input id={id} className="switch" type="checkbox" role="switch" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
    </Row>
  );
}

/** Mutually exclusive buttons; the pressed one is raised. */
/** `keyHints` shows ⌥1, ⌥2, … in the tooltips: the page's main control, which those keys pick (`useWindowKeys`). */
export function Segmented<T extends string>({ label, options, value, onChange, optionKeys = false, className }: { label: string; options: { value: T; label: string }[]; value: T | undefined; onChange: (v: T) => void; optionKeys?: boolean; className?: string }) {
  useOptionDigits(options.length, (i) => onChange(options[i].value), optionKeys);
  return (
    <div className={className ? `segmented ${className}` : "segmented"} role="group" aria-label={label}>
      {options.map((o, i) => (
        <button key={o.value} type="button" className="segmented__btn" aria-pressed={value === o.value} title={optionKeys ? `${o.label} (⌥${i + 1})` : undefined} onClick={() => onChange(o.value)}>
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** The search field above a Settings list. */
export function SettingsSearch({ label, query, onQuery }: { label: string; query: string; onQuery: (query: string) => void }) {
  return <input className="input settings-search" type="search" placeholder={label} aria-label={label} value={query} onChange={(e) => onQuery(e.target.value)} />;
}
