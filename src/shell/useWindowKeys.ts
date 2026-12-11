import { useEffect } from "react";
import { installPageKeys, isTextInput, keyVerdict, matchesBinding, type PageCommand } from "@burrow/ui";
import { usePageKeys } from "../commands/pageKeys";
import { useT } from "../i18n";
import { leaveTarget, useStore } from "../state/store";
import { SCROLLER } from "./usePageScroll";

/** The key that leaves a nested page or a field. */
export const LEAVE_KEY = "Escape";

/** The keys that walk the rows. */
export const ROW_KEYS = { next: ["ArrowDown", "J"], previous: ["ArrowUp", "K"] };

const pageRows = () => [...document.querySelectorAll<HTMLButtonElement>(".page button[data-row]")].filter((r) => !r.disabled);

/** The first row that shows in its list's scrolled area; the first row when none does. */
function firstInView(rows: HTMLButtonElement[]) {
  const scroller = rows[0].closest(SCROLLER);
  if (!scroller) return rows[0];
  const area = scroller.getBoundingClientRect();
  return rows.find((r) => r.getBoundingClientRect().bottom > area.top) ?? rows[0];
}

/** Moves the focus to the next or previous row of the page's list; the first move takes the first row in view, so the
 *  list stays where it is. */
function stepRow(step: 1 | -1) {
  const rows = pageRows();
  const at = rows.indexOf(document.activeElement as HTMLButtonElement);
  const next = at < 0 ? firstInView(rows) : rows[Math.min(Math.max(at + step, 0), rows.length - 1)];
  next.focus();
  next.scrollIntoView({ block: "nearest" });
}

const rowCommands = (direction: keyof typeof ROW_KEYS, step: 1 | -1, title: string): PageCommand[] =>
  ROW_KEYS[direction].map((binding) => ({ id: `row:${direction}:${binding}`, title, defaultBinding: binding, when: () => pageRows().length > 0, run: () => stepRow(step) }));

/** Esc in a text field leaves the field, after the field's own Esc had its turn. */
function leaveField(e: KeyboardEvent) {
  const field = e.target;
  if (e.defaultPrevented || !matchesBinding(e, LEAVE_KEY) || !(field instanceof HTMLElement) || !isTextInput(field) || keyVerdict(e) !== "run") return;
  field.blur();
  e.preventDefault();
}

/** The main window's keys outside the menu bar (`docs/ux.md` → Keys): Esc leaves a nested page like the header's
 *  crumb, ↓/J and ↑/K walk the rows. */
export function useWindowKeys() {
  const text = useT().settings.shortcuts;
  useEffect(() => installPageKeys(), []);
  usePageKeys([
    { id: "page:leave", title: text.leave, defaultBinding: LEAVE_KEY, skipInText: true, when: () => leaveTarget(useStore.getState()) !== null, run: () => void useStore.getState().leave() },
    ...rowCommands("next", 1, text.rows),
    ...rowCommands("previous", -1, text.rows),
  ]);
  useEffect(() => {
    window.addEventListener("keydown", leaveField);
    return () => window.removeEventListener("keydown", leaveField);
  }, []);
}
