import { api, type PayslipAdded } from "../api";
import { showError, undoToast } from "../lib/undoToast";
import { useStore } from "../state/store";

function opened(added: PayslipAdded | null) {
  if (!added) return;
  undoToast(added.label);
  useStore.getState().navigate({ page: "payslip", payslipId: added.id });
}

/** Adds the month's payslip to type by hand and opens it. */
export const enterPayslip = (year: number, month: number) => {
  api.payslipAdd(year, month).then(opened).catch(showError);
};

/** Asks for a PDF, adds the month's payslip with it and opens it. */
export const addPayslipPdf = (year: number, month: number) => {
  api.payslipAddPdf(year, month).then(opened).catch(showError);
};

/** Adds a PDF waiting in the Add sheet as the month's payslip and opens it. */
export const addWaitingPayslip = (token: string, year: number, month: number) =>
  api.payslipAddWaiting(token, year, month).then((added) => {
    useStore.getState().setAddPreview(null);
    opened(added);
  });

/** Keeps a PDF waiting in the Add sheet as an other document and opens it. */
export const addWaitingOther = (token: string) =>
  api.otherAddWaiting(token).then((added) => {
    useStore.getState().setAddPreview(null);
    undoToast(added.label);
    useStore.getState().navigate({ page: "other", otherId: added.id });
  });

/** Shows or hides the payslip panel beside the tax year page. */
export const togglePayslipPanel = () => {
  api
    .getSettings()
    .then((s) => api.updateSettings({ payslipPanel: !s.payslipPanel }))
    .catch(showError);
};
