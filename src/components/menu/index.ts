/** The app's one menu (ADR 0030): the menus of buttons and pop-up buttons, or at a point. */
import { useStore } from "../../state/store";
import type { MenuAt, MenuEntry } from "./types";

export type { MenuAt, MenuEntry, MenuItem } from "./types";
export { MenuHost } from "./MenuHost";
export { PopUpButton, type PopUpOption } from "./PopUpButton";

/** Opens a menu at a point or under an element; opening it again on the same element closes it. */
export function openMenu(entries: MenuEntry[], at: MenuAt, label?: string) {
  useStore.getState().openMenu(entries, at, label);
}

/** True while `element`'s menu is open, for its `aria-expanded`. */
export function useMenuOpenOn(element: HTMLElement | null): boolean {
  return useStore((s) => element !== null && s.menu?.at === element);
}
