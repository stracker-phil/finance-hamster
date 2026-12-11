import { useEffect, useRef, useState } from "react";
import type { LineChoice } from "../api";
import { useDocumentLineOptions } from "../queries/documents";
import { useCoversPdf } from "../lib/pdfCover";
import { useT } from "../i18n";

/** Shown rows keep their place, picked lines Rust no longer offers stay, new offers come last. */
function hold(earlier: LineChoice[], offered: LineChoice[], picked: Set<string>): LineChoice[] {
  const offeredIds = new Set(offered.map((o) => o.id));
  const kept = earlier.filter((o) => offeredIds.has(o.id) || picked.has(o.id));
  const keptIds = new Set(kept.map((o) => o.id));
  return [...kept, ...offered.filter((o) => !keptIds.has(o.id))];
}

/** The rows for `query`, held in place while the picker is open (stable controls). */
function useHeldRows(query: string, offered: LineChoice[] | undefined, picked: Set<string>): LineChoice[] {
  const [shown, setShown] = useState<{ query: string; offered: LineChoice[] | undefined; rows: LineChoice[] }>({ query, offered: undefined, rows: [] });
  if (shown.query !== query || shown.offered !== offered) {
    const rows = shown.query === query ? hold(shown.rows, offered ?? [], picked) : (offered ?? []);
    setShown({ query, offered, rows });
    return rows;
  }
  return shown.rows;
}

/** Bank lines to link to a document; it stays open so several can be toggled. A dated document's tax year narrows
 *  the lines to that year. */
export function LinePicker({
  documentId,
  year,
  linked,
  onToggle,
  onClose,
}: {
  documentId: string;
  year: number | null;
  /** The lines the document pays when the picker opens. */
  linked: string[];
  onToggle: (lineId: string, link: boolean) => void;
  onClose: () => void;
}) {
  const [query, setQuery] = useState("");
  const { data: offered, isFetched } = useDocumentLineOptions(documentId, query, true);
  const [picked, setPicked] = useState(() => new Set(linked));
  const rows = useHeldRows(query, offered, picked);
  const ref = useRef<HTMLDivElement>(null);
  useCoversPdf("popover", ref);
  const text = useT().documents.picker;
  const search = year === null ? text.search : text.searchIn(year);
  useEffect(() => {
    const away = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) onClose();
    };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [onClose]);
  const toggle = (id: string) => {
    const link = !picked.has(id);
    setPicked((before) => {
      const after = new Set(before);
      if (link) after.add(id);
      else after.delete(id);
      return after;
    });
    onToggle(id, link);
  };
  return (
    <div ref={ref} className="menu line-picker" role="dialog" aria-label={text.title}>
      <input
        className="input"
        autoFocus
        placeholder={search}
        aria-label={search}
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape" || (e.key === "Enter" && !e.nativeEvent.isComposing)) onClose();
        }}
      />
      <div className="line-picker__list scroller" role="listbox" aria-label={text.lines} aria-multiselectable>
        {rows.map((o) => {
          const on = picked.has(o.id);
          return (
            <button key={o.id} role="option" aria-selected={on} className="menu__item line-picker__row" onClick={() => toggle(o.id)}>
              <span className={`line-picker__box${on ? " line-picker__box--on" : ""}`} aria-hidden />
              <span className="line-picker__text">
                <span>{o.title}</span>
                <span className="add-doc__hint">{o.detail}</span>
              </span>
              <span className="choice__amount">{o.amount}</span>
            </button>
          );
        })}
        {isFetched && rows.length === 0 && <div className="line-picker__empty">{query.trim() ? text.noMatch : text.noLikely}</div>}
      </div>
      <div className="line-picker__footer">
        <span className="add-doc__hint">{text.hint}</span>
        <button type="button" className="btn btn--small" onClick={onClose}>
          {text.done}
        </button>
      </div>
    </div>
  );
}
