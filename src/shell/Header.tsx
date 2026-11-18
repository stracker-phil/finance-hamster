import { useRef, useState, type ReactNode } from "react";
import { openMenu, useMenuOpenOn } from "../components/menu";
import { useCommands } from "../queries/commands";
import { ChevronDown, ChevronLeft, Plus, Search, X } from "lucide-react";
import { FILTER_FIELD_ID, FILTER_PLACEHOLDER } from "../pages/pages";
import { useT } from "../i18n";
import type { Route } from "../state/route";
import { leaveTarget, useStore } from "../state/store";
import { runPageCommand } from "../commands/pageCommands";
import { titleFor, type HeaderTitle } from "./titles";
import { useCoversPdf } from "../lib/pdfCover";
import { routeOf } from "../lib/targets";
import { useElsewhere } from "../queries/year";


/** Where else the filter text turns up, under the field; ⌘↩ searches everywhere in the palette. */
function ElsewhereMenu({ query }: { query: string }) {
  const { data: matches = [] } = useElsewhere(query);
  const navigate = useStore((s) => s.navigate);
  const ref = useRef<HTMLDivElement>(null);
  useCoversPdf("popover", ref);
  const text = useT().shell.header;
  return (
    <div ref={ref} className="menu elsewhere" role="menu" aria-label={text.matchesElsewhere}>
      {matches.length > 0 && <div className="elsewhere__caption">{text.matchesElsewhere}</div>}
      {matches.map((match, i) => (
        <button key={i} className="menu-row" role="menuitem" onMouseDown={(e) => e.preventDefault()} onClick={() => navigate(routeOf(match.target))}>
          {match.label}
          <span className="menu-row__key">{match.place}</span>
        </button>
      ))}
      <button className="menu-row" role="menuitem" onMouseDown={(e) => e.preventDefault()} onClick={() => useStore.getState().searchEverywhere(query)}>
        {text.searchEverywhere}
        <span className="menu-row__key">⌘↩</span>
      </button>
    </div>
  );
}

function FilterField({ page }: { page: Route["page"] }) {
  const filter = useStore((s) => s.filter);
  const setFilter = useStore((s) => s.setFilter);
  const [focused, setFocused] = useState(false);
  const text = useT().shell.header;
  const scoped = FILTER_PLACEHOLDER[page];
  const placeholder = scoped ?? text.searchEverywhere;
  const key = scoped ? "⌘F" : "⌘K";
  return (
    <div className="filter-wrap">
      <label className="filter-field">
        <Search size={14} />
        <input
          id={FILTER_FIELD_ID}
          value={filter}
          placeholder={placeholder}
          aria-label={placeholder}
          onChange={(e) => setFilter(e.target.value)}
          onFocus={() => setFocused(true)}
          onBlur={() => setFocused(false)}
          onKeyDown={(e) => {
            if (e.key === "Escape" && filter) {
              e.stopPropagation();
              setFilter("");
            } else if (e.key === "Enter" && (e.metaKey || !scoped) && filter.trim()) {
              e.preventDefault();
              useStore.getState().searchEverywhere(filter);
            }
          }}
        />
        {filter ? (
          <button className="icon-btn icon-btn--tiny" onClick={() => setFilter("")} aria-label={text.clearFilter}>
            <X size={11} />
          </button>
        ) : (
          <span className="kbd">{key}</span>
        )}
      </label>
      {focused && filter.trim() && <ElsewhereMenu query={filter} />}
    </div>
  );
}

/** The + New menu's commands, run by id as the menu bar runs them. */
const NEW_ITEMS: { label: "importStatement" | "addInvoice" | "addPayslip" | "addOther" | "newSubscription"; command: string }[] = [
  { label: "importStatement", command: "statement:import" },
  { label: "addInvoice", command: "document:add" },
  { label: "addPayslip", command: "payslip:add" },
  { label: "addOther", command: "other:add" },
  { label: "newSubscription", command: "subscription:new" },
];

function NewMenu() {
  const [button, setButton] = useState<HTMLButtonElement | null>(null);
  const open = useMenuOpenOn(button);
  const { data: commands = [] } = useCommands();
  const text = useT().shell.header;
  const show = () => {
    if (!button) return;
    const entries = NEW_ITEMS.map((item) => ({
      text: text[item.label],
      hint: commands.find((c) => c.id === item.command)?.shortcut ?? undefined,
      run: () => runPageCommand(item.command),
    }));
    openMenu(entries, button, text.newMenu);
  };
  return (
    <button ref={setButton} className="btn new-btn" aria-haspopup="menu" aria-expanded={open} onClick={show}>
      <Plus size={15} />
      {text.newMenu}
      <ChevronDown size={12} />
    </button>
  );
}

/** On a nested page, the way out it shares with Esc (`leave`), named after the page it leads to. */
function Crumb() {
  const label = useStore((s) => {
    const target = leaveTarget(s);
    return target && titleFor(target).title;
  });
  const leave = useStore((s) => s.leave);
  const text = useT().shell.header;
  if (!label) return null;
  return (
    <>
      <button className="icon-btn" onClick={() => leave()} aria-label={text.backTo(label)}>
        <ChevronLeft size={16} />
      </button>
      <span className="header__crumb">{label} /</span>
    </>
  );
}

/** The page header: crumb, title, page controls, the page's trailing control, filter field and New menu. The
 *  trailing control sits before the filter field, so the field and New stay in place on every page. */
export function Header({ route, title, controls, trailing }: { route: Route; title: HeaderTitle; controls?: ReactNode; trailing?: ReactNode }) {
  return (
    <header className="header" data-tauri-drag-region>
      <Crumb />
      <h1 className="header__title">{title.title}</h1>
      {title.sub && <span className="header__sub">{title.sub}</span>}
      {controls && <div className="header__slot">{controls}</div>}
      <div className="header__spacer" data-tauri-drag-region />
      {trailing}
      <FilterField page={route.page} />
      <NewMenu />
    </header>
  );
}
