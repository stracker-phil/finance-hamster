import { useEffect } from "react";
import { isTypingTarget, keysCovered } from "../commands/pageKeys";
import { useStore } from "../state/store";
import { SCROLLER } from "./usePageScroll";

/** The key that leaves, and its label in Settings → Shortcuts. */
export const LEAVE_KEY = { key: "Escape", label: "esc" };

/** Esc leaves a nested page like the header's crumb does; Esc in a field leaves the field first. */
function leave(e: KeyboardEvent) {
  if (!isTypingTarget(e.target)) return useStore.getState().leave();
  e.target.blur();
  return true;
}

/** The first row that shows in its list's scrolled area; the first row when none does. */
function firstInView(rows: HTMLButtonElement[]) {
  const scroller = rows[0].closest(SCROLLER);
  if (!scroller) return rows[0];
  const area = scroller.getBoundingClientRect();
  return rows.find((r) => r.getBoundingClientRect().bottom > area.top) ?? rows[0];
}

/** The keys that walk the rows, as `KeyboardEvent.key` names them, each with the label Settings → Shortcuts shows. */
export const ROW_KEYS = {
  next: { ArrowDown: "↓", j: "J" },
  previous: { ArrowUp: "↑", k: "K" },
};

/** ↓/J and ↑/K move the focus to the next or previous row of the page's list; the first press takes the first row in
 *  view, so the list stays where it is. */
function stepRow(e: KeyboardEvent) {
  const step = e.key in ROW_KEYS.next ? 1 : e.key in ROW_KEYS.previous ? -1 : 0;
  if (!step || isTypingTarget(e.target)) return false;
  const rows = [...document.querySelectorAll<HTMLButtonElement>(".page button[data-row]")].filter((r) => !r.disabled);
  if (rows.length === 0) return false;
  const at = rows.indexOf(document.activeElement as HTMLButtonElement);
  const next = at < 0 ? firstInView(rows) : rows[Math.min(Math.max(at + step, 0), rows.length - 1)];
  next.focus();
  next.scrollIntoView({ block: "nearest" });
  return true;
}

/** The main window's keys outside the menu bar (`docs/ux.md` → Keys); page keys and sheets come first. */
export function useWindowKeys() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey || keysCovered()) return;
      let handled = false;
      if (e.key === LEAVE_KEY.key) handled = leave(e);
      else if (!e.shiftKey) handled = stepRow(e);
      if (handled) e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}
