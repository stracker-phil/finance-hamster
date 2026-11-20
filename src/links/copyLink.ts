import { api } from "../api";
import { t } from "../i18n";
import { showError } from "../lib/undoToast";
import { useStore } from "../state/store";

/** Copies the link to the page shown (ADR 0087). */
export function copyLink() {
  api
    .linkCurrent()
    .then(async (link) => {
      if (!link) return;
      await navigator.clipboard.writeText(link.url);
      useStore.getState().showToast("success", t().shell.linkCopied(link.title));
    })
    .catch(showError);
}
