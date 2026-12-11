import { useEffect, useRef } from "react";
import { isMenuOpen } from "@burrow/ui";
import { useStore } from "../state/store";

/** Typing in a field never triggers a page key. */
export function isTypingTarget(target: EventTarget | null): target is HTMLElement {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName);
}

/** Whether a sheet covers the page. */
const sheetOpen = () => document.querySelector(".overlay") !== null;

/** A sheet, a menu or the palette over the page takes the keys first. */
export function keysCovered() {
  return isMenuOpen() || useStore.getState().paletteOpen || sheetOpen();
}

/** Return and Space on a focused control press that control, never a page key. */
const pressesControl = (e: KeyboardEvent) =>
  (e.key === "Enter" || e.key === " ") && e.target instanceof Element && e.target.closest("button, a, [role=menuitem], [role=option]") !== null;

/** Calls the latest `handle` for each key press the page may answer: none while typing, while something covers the
 *  page or once another listener took it, and none for a held key's repeats (a held Return must not decide line
 *  after line). `handle` returns whether it used the key. */
function usePageKeydown(handle: (e: KeyboardEvent) => boolean, active: boolean) {
  const current = useRef(handle);
  useEffect(() => {
    current.current = handle;
  });
  useEffect(() => {
    if (!active) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.repeat || e.defaultPrevented || isTypingTarget(e.target) || keysCovered()) return;
      if (current.current(e)) e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [active]);
}

/** Single keys a page answers to while it shows (Review's A, S, I, J): `keys` maps a key to its action. Keys with
 *  ⌘, ⌃ or ⌥ belong to the menu bar. */
export function usePageKeys(keys: Record<string, () => void>) {
  usePageKeydown((e) => {
    if (e.metaKey || e.ctrlKey || e.altKey || pressesControl(e)) return false;
    const action = keys[e.key.toLowerCase()] ?? keys[e.key];
    action?.();
    return !!action;
  }, true);
}

/** How Settings → Shortcuts shows the option keys. */
export const OPTION_KEYS_LABEL = "⌥1–⌥9";

/** A segmented control's tooltips naming the ⌥1–⌥9 key that picks each option. */
export function optionKeyTitles<T extends string>(options: readonly T[], labels: Record<T, string>): Record<T, string> {
  return Object.fromEntries(options.map((option, i) => [option, `${labels[option]} (⌥${i + 1})`])) as Record<T, string>;
}

/** ⌥1 to ⌥9 pick an option of the page's main choice by its position, through the same `choose` a click runs. */
export function useOptionDigits(count: number, choose: (index: number) => void, active = true) {
  usePageKeydown((e) => {
    if (!e.altKey || e.metaKey || e.ctrlKey || e.shiftKey) return false;
    const digit = /^Digit([1-9])$/.exec(e.code)?.[1];
    if (!digit) return false;
    const index = Number(digit) - 1;
    if (index >= count) return false;
    choose(index);
    return true;
  }, active);
}
