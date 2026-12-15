import { api } from "../api";
import { t } from "../i18n";
import { showError } from "../lib/undoToast";
import { copyWithToast } from "@burrow/ui";

/** Copies the link to the page shown (ADR 0087). */
export function copyLink() {
  api
    .linkCurrent()
    .then((link) => link && copyWithToast(link.url, t().shell.linkCopied(link.title), t().components.copyFailed))
    .catch(showError);
}
