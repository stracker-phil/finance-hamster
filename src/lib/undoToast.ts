import { recordUsage, toast } from "@burrow/ui";
import { api, toAppError } from "../api";
import { t } from "../i18n";

/** Shows what went wrong as an error toast, after `label` (what failed) if given, and notes the error's kind in the
 *  log; its text stays out of the log, since it can name the owner's data. */
export function showError(e: unknown, label?: string) {
  const { kind, message } = toAppError(e);
  void api.logFrontendError(`Error toast (${kind})`).catch(() => {});
  recordUsage({ event: "error", kind });
  toast("error", label ? `${label}: ${message}` : message);
}

const WORDS = {
  undo: { done: (label: string) => t().components.undid(label), none: () => t().components.nothingToUndo },
  redo: { done: (label: string) => t().components.redid(label), none: () => t().components.nothingToRedo },
};

/** Undoes or redoes the newest change, as a new journaled op, and says what happened. Every Undo and Redo runs this:
 *  the menu, ⌘Z, the palette and the toasts' Undo button. */
export function undoChange(which: keyof typeof WORDS) {
  api[which]()
    .then((label) => {
      if (label) toast("success", WORDS[which].done(label));
      else toast("info", WORDS[which].none());
    })
    .catch(showError);
}

/** Says what changed, with Undo. */
export const undoToast = (label: string) => toast("success", label, { label: t().components.undo, run: () => undoChange("undo") });
