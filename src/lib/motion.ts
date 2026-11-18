import { type RefObject, useLayoutEffect, useRef } from "react";

type MotionToken = "--motion-fast" | "--motion-base" | "--motion-slow";

/** A motion token's duration in ms, as the stylesheet sets it (0 under reduced motion, or without styles). */
function motionMs(token: MotionToken): number {
  const value = getComputedStyle(document.documentElement).getPropertyValue(token).trim();
  const ms = Number.parseFloat(value);
  if (!Number.isFinite(ms)) return 0;
  return value.endsWith("ms") ? ms : ms * 1000;
}

/** The stylesheet's `--ease-out` curve. */
function easeOut(): string {
  return getComputedStyle(document.documentElement).getPropertyValue("--ease-out").trim() || "ease-out";
}

export interface ListGlideOptions {
  /** The edge the list grows from: a stack fixed to the bottom measures rows by their bottom edge, so a row that
   *  grows upward stays put. */
  anchor?: "top" | "bottom";
  /** Also glide when rows join or leave (the rows that stay move); without it, a search that hides or adds rows
   *  shows the result at once. */
  whenRowsChange?: boolean;
}

/** Rows inside `list` marked `data-glide="<key>"` glide to a new place, also into another section, instead of
 *  jumping; by default only while the same keys show. */
export function useListGlide(list: RefObject<HTMLElement | null>, { anchor = "top", whenRowsChange = false }: ListGlideOptions = {}) {
  const before = useRef<Map<string, number> | null>(null);
  useLayoutEffect(() => {
    const element = list.current;
    if (!element) return;
    const edge = (box: DOMRect) => (anchor === "top" ? box.top : box.bottom);
    const origin = edge(element.getBoundingClientRect());
    const rows = [...element.querySelectorAll<HTMLElement>("[data-glide]")].map((row) => ({ row, key: row.dataset.glide ?? "" }));
    const now = new Map(rows.map(({ row, key }) => [key, edge(row.getBoundingClientRect()) - origin]));
    const previous = before.current;
    before.current = now;
    const ms = motionMs("--motion-slow");
    const sameKeys = previous !== null && previous.size === now.size && [...now.keys()].every((key) => previous.has(key));
    if (!previous || !(sameKeys || whenRowsChange) || ms === 0) return;
    const easing = easeOut();
    for (const { row, key } of rows) {
      const was = previous.get(key);
      const top = now.get(key);
      if (was === undefined || top === undefined || was === top || typeof row.animate !== "function") continue;
      row.animate([{ transform: `translateY(${was - top}px)` }, { transform: "none" }], { duration: ms, easing });
    }
  });
}
