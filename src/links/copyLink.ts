import { api } from "../api";
import { t } from "../i18n";
import { showError } from "../lib/undoToast";
import { toast } from "@burrow/ui";

/** Copies the link to the page shown (ADR 0087). */
export function copyLink() {
  api
    .linkCurrent()
    .then(async (link) => {
      if (!link) return;
      await navigator.clipboard.writeText(link.url);
      toast("success", t().shell.linkCopied(link.title));
    })
    .catch(showError);
}
