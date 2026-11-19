import { useEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { useCoversPdf } from "../lib/pdfCover";
import { useStore } from "../state/store";

interface Props {
  label: string;
  /** The button that opens it: a press on it is left to its own toggle, and focus returns to it. */
  anchor: RefObject<HTMLElement | null>;
  onClose: () => void;
  className: string;
  children: ReactNode;
}

const FOCUSABLE = 'button:not(:disabled), input:not(:disabled), [tabindex]:not([tabindex="-1"])';

/** A panel under its toolbar button, as in Taskboard. Escape and a press outside close it, unless a menu opened
 *  inside it is open; focus moves in and goes back to the button when it closes. */
export function Popover({ label, anchor, onClose, className, children }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const onCloseRef = useRef(onClose);
  useEffect(() => {
    onCloseRef.current = onClose;
  });
  const [opener] = useState(() => anchor.current);
  useCoversPdf("popover", ref);

  useEffect(() => {
    const panel = ref.current;
    panel?.querySelector<HTMLElement>(FOCUSABLE)?.focus();
    return () => {
      const active = document.activeElement;
      const focusLost = !active || active === document.body || !!panel?.contains(active);
      if (focusLost && opener?.isConnected) opener.focus();
    };
  }, [opener]);

  useEffect(() => {
    const menuOpen = () => useStore.getState().menu !== null;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || menuOpen()) return;
      e.stopPropagation();
      onCloseRef.current();
    };
    const onPress = (e: MouseEvent) => {
      const target = e.target as Node;
      if (menuOpen() || ref.current?.contains(target) || anchor.current?.contains(target)) return;
      onCloseRef.current();
    };
    window.addEventListener("keydown", onKey, true);
    document.addEventListener("mousedown", onPress, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      document.removeEventListener("mousedown", onPress, true);
    };
  }, [anchor]);

  return (
    <div ref={ref} className={`popover ${className}`} role="dialog" aria-label={label}>
      {children}
    </div>
  );
}
