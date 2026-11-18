import { useEffect } from "react";
import { api } from "../api";
import { useStore, type AddKind } from "../state/store";
import { showError } from "../lib/undoToast";

/** Asks for a PDF and opens the Add sheet on `kind`; `lineId` or `itemKey` is what it was opened for, which the
 *  sheet starts on. */
function startAdd(kind: AddKind, preset: { lineId?: string; itemKey?: string } = {}) {
  api
    .documentAddChoose(preset.lineId ?? null, preset.itemKey ?? null)
    .then((preview) => {
      if (preview) useStore.getState().setAddPreview(preview, kind);
    })
    .catch(showError);
}

export const startAddDocument = () => startAdd("invoice");
export const startAddPayslip = () => startAdd("payslip");
export const startAddOther = () => startAdd("other");

/** Asks for the invoice of one bank line; the sheet starts on that line instead of its own best guess. */
export const attachInvoiceTo = (lineId: string) => startAdd("invoice", { lineId });

/** Asks for an invoice counted on one item; the sheet starts on that item. */
export const addDocumentFor = (itemKey: string) => startAdd("invoice", { itemKey });

/** Invoices dropped on the window arrive read by Rust: the sheet opens, or a toast says why not. */
export function useDroppedDocuments() {
  useEffect(() => {
    const unlisten = api.listen("add_ready", ({ preview, error }) => {
      if (preview) useStore.getState().setAddPreview(preview);
      else if (error) useStore.getState().showToast("error", error);
    });
    return () => void unlisten.then((stop) => stop()).catch(() => {});
  }, []);
}
