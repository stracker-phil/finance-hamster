import { api, type DocumentStep } from "../api";
import { useStore } from "../state/store";
import { t } from "../i18n";
import { showError } from "../lib/undoToast";
import { confirm } from "../components/ConfirmSheet";
import { toast } from "@burrow/ui";

/** Runs one lifecycle step and says how it went. */
export function runStep(id: string, step: DocumentStep) {
  return api
    .documentStep(id, step)
    .then((label) => toast("success", label))
    .catch(showError);
}

/** Unlocks a finished document after asking. */
export async function unlock(id: string) {
  const text = t().documents.unlock;
  const confirmed = await confirm({ title: text.title, text: text.text, action: text.action });
  if (confirmed) await runStep(id, { kind: "unlock" });
}

/** Adds a standing invoice's draft for `year` after asking, so a stray click adds no copy, then opens the draft to link
 *  that year's payments. */
export async function continueNextYear(id: string, year: number) {
  const text = t().documents.standing;
  const confirmed = await confirm({ title: text.title(year), text: text.text(year), action: text.action(year), safe: true });
  if (!confirmed) return;
  await api
    .documentContinue(id)
    .then((continued) => {
      toast("success", continued.label);
      useStore.getState().navigate({ page: "document", documentId: continued.id, year: null });
    })
    .catch(showError);
}
