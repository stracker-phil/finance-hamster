import { useEffect, useLayoutEffect, type RefObject } from "react";
import { useStore } from "../state/store";

/** The element each page scrolls its content in; a page with a side panel lists its main scroller first. */
export const SCROLLER = ".page-scroll, .year-layout__main";

/** How long a returning page may take to load enough content to reach its scroll position and its focused row. */
const RESTORE_MS = 1500;

/** Tells the store where the page's list is scrolled to; on each route scrolls the list where the store says (the top
 *  on a new visit, where it was left on Back or Forward) and focuses the row that had the focus, once the content is
 *  there. */
export function usePageScroll(page: RefObject<HTMLElement | null>) {
  const route = useStore((s) => s.route);

  useEffect(() => {
    const onScroll = (e: Event) => {
      if (e.target instanceof Element && e.target === page.current?.querySelector(SCROLLER)) useStore.getState().noteScroll(e.target.scrollTop);
    };
    document.addEventListener("scroll", onScroll, true);
    return () => document.removeEventListener("scroll", onScroll, true);
  }, [page]);

  useLayoutEffect(() => {
    const { scroll: target, focusRow } = useStore.getState();
    const root = page.current;
    const scroller = root?.querySelector(SCROLLER);
    if (!root) return;
    let scrolled = !scroller || !target;
    if (scroller && !target) scroller.scrollTop = 0;
    let focused = !focusRow;
    const reach = () => {
      if (!scrolled && scroller) {
        scroller.scrollTop = target;
        scrolled = scroller.scrollTop >= target - 1;
      }
      if (!focused) {
        const row = [...root.querySelectorAll<HTMLElement>("[data-row]")].find((r) => r.dataset.row === focusRow);
        row?.focus({ preventScroll: true });
        focused = !!row;
      }
      return scrolled && focused;
    };
    if (reach()) return;
    // The owner's own scrolling wins over a list that is still loading.
    const giveUp = () => {
      scrolled = true;
    };
    const grown = new MutationObserver(() => reach() && stop());
    const timer = window.setTimeout(() => stop(), RESTORE_MS);
    function stop() {
      grown.disconnect();
      window.clearTimeout(timer);
      scroller?.removeEventListener("wheel", giveUp);
      scroller?.removeEventListener("keydown", giveUp);
    }
    grown.observe(root, { childList: true, subtree: true });
    scroller?.addEventListener("wheel", giveUp, { passive: true });
    scroller?.addEventListener("keydown", giveUp);
    return stop;
  }, [page, route]);
}
