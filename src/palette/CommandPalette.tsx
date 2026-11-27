import { useState, type KeyboardEvent } from "react";
import { Search } from "lucide-react";
import { api, type CommandInfo } from "../api";
import { Modal } from "../components/Modal";
import { useT } from "../i18n";
import { ranked } from "../lib/rank";
import { routeOf } from "../lib/targets";
import { useCommands } from "../queries/commands";
import { useElsewhere } from "../queries/year";
import { useStore } from "../state/store";
import { showError } from "../lib/undoToast";

const withoutPalette = (commands: CommandInfo[]) => commands.filter((c) => c.id !== "palette:open");

const close = () => useStore.getState().setPaletteOpen(false);

function run(id: string) {
  close();
  api.runCommand(id).catch(showError);
}

interface Option {
  key: string;
  label: string;
  hint?: string;
  /** A match for the text before the one typed, shown until the new matches arrive. */
  stale?: boolean;
  go: () => void;
}

/** ⌘K command palette, ranked by name (ADR 0031), followed by the documents and bank lines the text matches. */
function Palette() {
  const { data = [] } = useCommands();
  const text = useT().shell.palette;
  const [query, setQuery] = useState(() => useStore.getState().paletteQuery);
  const [active, setActive] = useState(0);
  const { data: elsewhere = [], isPlaceholderData: elsewhereIsOld } = useElsewhere(query);
  const results: Option[] = [
    ...ranked(withoutPalette(data), query, (c) => [c.title, c.id]).map((c) => ({ key: c.id, label: c.title, hint: c.shortcut ?? undefined, go: () => run(c.id) })),
    ...elsewhere.map((match, i) => ({
      key: `match-${i}`,
      label: match.label,
      hint: match.place,
      stale: elsewhereIsOld,
      go: () => {
        close();
        useStore.getState().navigate(routeOf(match.target));
      },
    })),
  ];
  const count = results.length;
  const picked = Math.min(active, Math.max(count - 1, 0));
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const step = e.key === "ArrowDown" ? 1 : -1;
      if (count > 0) setActive((picked + step + count) % count);
    } else if (e.key === "Enter" && !e.nativeEvent.isComposing && results[picked]) {
      e.preventDefault();
      if (!results[picked].stale) results[picked].go();
    }
  };
  return (
    <Modal className="palette" labelledBy="palette-input" dismissOnScrim onClose={close}>
      <label className="palette__search">
        <Search size={16} />
        <input
          id="palette-input"
          autoFocus
          placeholder={text.placeholder}
          aria-label={text.search}
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setActive(0);
          }}
          onKeyDown={onKeyDown}
        />
      </label>
      <div className="palette__list scroller" role="listbox" aria-label={text.commands}>
        {results.length === 0 && <div className="palette__empty">{text.empty}</div>}
        {results.map((option, i) => (
          <button key={option.key} className="menu-row" role="option" aria-selected={i === picked} onMouseMove={() => setActive(i)} onClick={option.go}>
            {option.label}
            {option.hint && <span className="menu-row__key">{option.hint}</span>}
          </button>
        ))}
      </div>
    </Modal>
  );
}

export function CommandPalette() {
  const open = useStore((s) => s.paletteOpen);
  return open ? <Palette /> : null;
}
