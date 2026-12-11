import { useEffect, useRef, useState } from "react";
import { AlertTriangle, CheckCircle2, Info, X } from "lucide-react";
import { useT } from "../i18n";
import { useStore, type Toast } from "../state/store";
import { useCoversPdf } from "../lib/pdfCover";
import { useListGlide } from "../lib/motion";

const AUTO_DISMISS_MS = { success: 2500, info: 4000, error: 8000 };
/** A toast with an action (Undo) stays long enough to reach it. */
const ACTION_DISMISS_MS = 10_000;

/** A shown toast; a `gone` one is dismissed and only keeps its slot while the pointer is over the stack. */
interface Slot {
  toast: Toast;
  gone: boolean;
}

function ToastItem({ toast, gone }: Slot) {
  const dismiss = useStore((s) => s.dismissToast);
  const ref = useRef<HTMLDivElement>(null);
  useCoversPdf("float", ref, !gone);
  useEffect(() => {
    if (gone) return;
    const ttl = toast.action ? ACTION_DISMISS_MS : AUTO_DISMISS_MS[toast.kind];
    const timer = setTimeout(() => dismiss(toast.id), ttl);
    return () => clearTimeout(timer);
  }, [toast, gone, dismiss]);
  const [details, setDetails] = useState(false);
  const text = useT().components;
  const Icon = toast.kind === "error" ? AlertTriangle : toast.kind === "success" ? CheckCircle2 : Info;
  const [headline, ...rest] = toast.kind === "error" ? errorLines(toast.message) : [toast.message];
  const role = gone ? undefined : toast.kind === "error" ? "alert" : "status";
  return (
    <div ref={ref} data-glide={toast.id} className={`toast toast--${toast.kind}${gone ? " toast--gone" : ""}`} role={role} aria-hidden={gone || undefined}>
      {/* Above the message, so opening it moves nothing on the toast's line. */}
      {details && <pre className="toast__details scroller">{rest.join("\n")}</pre>}
      <div className="toast__line">
        <Icon size={16} />
        <span className="toast__text">
          {toast.kind === "error" && <strong className="toast__title">{text.somethingWrong}{toast.count > 1 ? ` (×${toast.count})` : ""}</strong>}
          {toast.kind !== "error" && toast.count > 1 && <span className="toast__count">×{toast.count} </span>}
          <span>{headline}</span>
          {rest.length > 0 && (
            <>
              {" "}
              {/* Both labels share one cell, so the button keeps its width. */}
              <button className="link-btn toast__toggle" aria-expanded={details} onClick={() => setDetails((d) => !d)}>
                <span className={details ? "toast__toggle-off" : undefined} aria-hidden={details}>{text.details}</span>
                <span className={details ? undefined : "toast__toggle-off"} aria-hidden={!details}>{text.hideDetails}</span>
              </button>
            </>
          )}
        </span>
        {toast.action && (
          <button
            className="link-btn"
            onClick={() => {
              dismiss(toast.id);
              toast.action?.run();
            }}
          >
            {toast.action.label}
          </button>
        )}
        <button className="icon-btn icon-btn--tiny" aria-label={text.dismiss} onClick={() => dismiss(toast.id)}>
          <X size={13} />
        </button>
      </div>
    </div>
  );
}

/** First line is the headline; the raw remainder hides behind "Details". */
function errorLines(message: string): string[] {
  const clean = message.replace(/^Unexpected error:\s*/, "").trim();
  const [first, ...rest] = clean.split(/\n+/);
  const headline = first.length > 160 ? `${first.slice(0, 157)}…` : first;
  const detail = [first.length > 160 ? first : null, ...rest].filter((l): l is string => !!l);
  return [headline, ...detail];
}

/** The store's toasts in the slots shown before: while the pointer is over the stack, a dismissed one keeps its
 *  slot, so the next toast never slides under the cursor; a new one joins on top. */
function keepSlots(shown: Slot[], toasts: Toast[], hovered: boolean): Slot[] {
  if (!hovered) return toasts.map((toast) => ({ toast, gone: false }));
  const live = new Map(toasts.map((toast) => [toast.id, toast]));
  const kept = shown.map(({ toast }) => ({ toast: live.get(toast.id) ?? toast, gone: !live.has(toast.id) }));
  const known = new Set(shown.map(({ toast }) => toast.id));
  return [...kept, ...toasts.filter((toast) => !known.has(toast.id)).map((toast) => ({ toast, gone: false }))];
}

/** Bottom right, newest on top, so a new toast never moves one under the cursor; dismissed slots collapse, gliding,
 *  once the pointer leaves the stack. */
export function Toasts() {
  const toasts = useStore((s) => s.toasts);
  const [hovered, setHovered] = useState(false);
  const [seen, setSeen] = useState({ toasts, hovered });
  const [slots, setSlots] = useState<Slot[]>(() => keepSlots([], toasts, false));
  if (seen.toasts !== toasts || seen.hovered !== hovered) {
    setSeen({ toasts, hovered });
    setSlots(keepSlots(slots, toasts, hovered));
  }
  const stack = useRef<HTMLDivElement>(null);
  useListGlide(stack, { anchor: "bottom", whenRowsChange: true });
  return (
    <div ref={stack} className="toasts" onPointerEnter={() => setHovered(true)} onPointerLeave={() => setHovered(false)}>
      {slots.map(({ toast, gone }) => (
        <ToastItem key={toast.id} toast={toast} gone={gone} />
      ))}
    </div>
  );
}
