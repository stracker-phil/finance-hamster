import { api, toAppError } from "../api";
import { t } from "../i18n";
import { useStore } from "../state/store";

export const showError = (e: unknown) => useStore.getState().showToast("error", toAppError(e).message);

const WORDS = {
  undo: { done: (label: string) => t().components.undid(label), none: () => t().components.nothingToUndo },
  redo: { done: (label: string) => t().components.redid(label), none: () => t().components.nothingToRedo },
};

/** Undoes or redoes the newest change, as a new journaled op, and says what happened. Every Undo and Redo runs this:
 *  the menu, ⌘Z, the palette and the toasts' Undo button. */
export function undoChange(which: keyof typeof WORDS) {
  const { showToast } = useStore.getState();
  api[which]()
    .then((label) => {
      if (label) showToast("success", WORDS[which].done(label));
      else showToast("info", WORDS[which].none());
    })
    .catch(showError);
}

/** Says what changed, with Undo. */
export const undoToast = (label: string) => useStore.getState().showToast("success", label, { label: t().components.undo, run: () => undoChange("undo") });
