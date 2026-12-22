import { useEffect, useRef } from "react";
import { useOverlays, type Overlay } from "@burrow/ui";
import { api, toAppError, type Covers, type Hole } from "../api";

/** Room around an overlay's box for its hairline outline; its drop shadow can't fall on the native view. */
const OUTLINE = 1;

const NOTHING: Covers = { hidden: false, holes: [], clickThrough: false };

/** The rounded boxes an element draws; one with `display: contents` draws only its children. */
function holesOf(element: Element): Hole[] {
  const style = getComputedStyle(element);
  if (style.display === "contents") return [...element.children].flatMap(holesOf);
  const box = element.getBoundingClientRect();
  if (box.width <= 0 || box.height <= 0) return [];
  const frame = { x: box.left - OUTLINE, y: box.top - OUTLINE, width: box.width + 2 * OUTLINE, height: box.height + 2 * OUTLINE };
  return [{ frame, radius: (parseFloat(style.borderTopLeftRadius) || 0) + OUTLINE }];
}

/** The elements cut out of the preview. */
const cutOut = (covers: readonly Overlay[]) => covers.flatMap((c) => (c.kind !== "sheet" && c.element ? [c.element] : []));

/** What the open overlays ask of the native PDF preview (ADR 0057): a sheet hides it, any other overlay is cut out
 *  of it, and while a menu or popover is open, clicks on the preview go to the page, so they close it. */
export function coversOf(covers: readonly Overlay[]): Covers {
  return {
    hidden: covers.some((c) => c.kind === "sheet"),
    holes: cutOut(covers).flatMap(holesOf),
    clickThrough: covers.some((c) => c.kind === "menu" || c.kind === "popover"),
  };
}

const LAYOUT_EVENTS = ["resize", "animationend", "transitionend"] as const;

/** Calls `onChange` when any of `elements` moves or changes size; returns the function that stops watching. */
function watchLayout(elements: HTMLElement[], onChange: () => void): () => void {
  // jsdom has no ResizeObserver.
  const resized = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(onChange);
  const changed = new MutationObserver(onChange);
  for (const element of elements) {
    resized?.observe(element);
    changed.observe(element, { attributes: true, childList: true, subtree: true });
  }
  for (const name of LAYOUT_EVENTS) window.addEventListener(name, onChange, true);
  return () => {
    resized?.disconnect();
    changed.disconnect();
    for (const name of LAYOUT_EVENTS) window.removeEventListener(name, onChange, true);
  };
}

/** Tells Rust what covers the preview whenever an overlay of the window (Burrow's registry) opens, closes, moves or
 *  changes size. */
export function usePdfCovers() {
  const covers = useOverlays();
  const sent = useRef(JSON.stringify(NOTHING));
  useEffect(() => {
    const send = () => {
      const payload = coversOf(covers);
      const key = JSON.stringify(payload);
      if (key === sent.current) return;
      sent.current = key;
      api.pdfViewCover(payload).catch((e: unknown) => api.logFrontendError(`PDF preview: ${toAppError(e).message}`).catch(() => {}));
    };
    let frame = 0;
    const sendNextFrame = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(send);
    };
    send();
    const stop = watchLayout(cutOut(covers), sendNextFrame);
    return () => {
      cancelAnimationFrame(frame);
      stop();
    };
  }, [covers]);
}
