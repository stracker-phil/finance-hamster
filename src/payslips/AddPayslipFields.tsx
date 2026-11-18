import { useEffect, useId, useState } from "react";
import { api } from "../api";
import { PopUpButton } from "../components/menu";
import { useT } from "../i18n";
import { showError } from "../lib/undoToast";
import { usePayslipsYear } from "../queries/payslips";
import { useOpenTaxYears } from "../queries/taxYears";
import { addWaitingOther, addWaitingPayslip } from "./flow";

/** The Add sheet's payslip side: which open tax year and month the dropped PDF is for, guessed from its top. */
export function AddPayslipFields({ token, onCancel }: { token: string; onCancel: () => void }) {
  const id = useId();
  const text = useT().payslips;
  const cancel = useT().documents.add.cancel;
  const open = useOpenTaxYears();
  const [year, setYear] = useState<number | null>(null);
  const [month, setMonth] = useState<number | null>(null);
  const [guessed, setGuessed] = useState(false);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    api
      .payslipGuess(token)
      .then((guess) => {
        if (!guess) return;
        setYear(guess[0]);
        setMonth(guess[1]);
        setGuessed(true);
      })
      .catch(() => undefined);
  }, [token]);
  // Without a guess, the newest open year; none while no year is open.
  const chosenYear = year ?? open.at(0) ?? null;
  const { data } = usePayslipsYear(chosenYear ?? 0, chosenYear !== null && open.includes(chosenYear));
  // Unless the PDF names it, the first month still without a payslip.
  const chosenMonth = month ?? data?.months.find((m) => m.id === null)?.month ?? 1;
  const chosen = data?.months.find((m) => m.month === chosenMonth);
  const taken = chosen?.id != null;
  const add = () => {
    if (chosenYear === null) return;
    setBusy(true);
    addWaitingPayslip(token, chosenYear, chosenMonth).catch((e: unknown) => {
      showError(e);
      setBusy(false);
    });
  };
  return (
    <>
      <div className="add-doc__grid">
        <label htmlFor={`${id}-year`}>{text.taxYear}</label>
        <PopUpButton id={`${id}-year`} value={chosenYear ?? 0} options={open.map((y) => ({ value: y, label: String(y) }))} onChange={setYear} />
        <label htmlFor={`${id}-month`}>{text.month}</label>
        <div className="add-doc__field">
          <PopUpButton
            id={`${id}-month`}
            value={chosenMonth}
            options={(data?.months ?? []).map((m) => ({ value: m.month, label: m.id ? `${m.name} · ${text.taken}` : m.name }))}
            onChange={setMonth}
          />
          {guessed && <span className="add-doc__hint">{text.fromPdf}</span>}
        </div>
      </div>
      <p className="add-doc__hint" role={taken ? "alert" : undefined}>
        {taken && chosen && chosenYear !== null ? text.monthTaken(chosen.name, chosenYear) : " "}
      </p>
      <div className="actions">
        <button type="button" className="btn" onClick={onCancel}>
          {cancel}
        </button>
        <button type="button" className="btn btn--primary" disabled={busy || taken || chosenYear === null || !open.includes(chosenYear)} onClick={add}>
          {text.addPayslip}
        </button>
      </div>
    </>
  );
}

/** The Add sheet's other-document side: kept as it is, titled after its file name. */
export function AddOtherFields({ token, onCancel }: { token: string; onCancel: () => void }) {
  const text = useT().payslips;
  const cancel = useT().documents.add.cancel;
  const [busy, setBusy] = useState(false);
  const add = () => {
    setBusy(true);
    addWaitingOther(token).catch((e: unknown) => {
      showError(e);
      setBusy(false);
    });
  };
  return (
    <div className="actions">
      <button type="button" className="btn" onClick={onCancel}>
        {cancel}
      </button>
      <button type="button" className="btn btn--primary" disabled={busy} onClick={add}>
        {text.addOtherButton}
      </button>
    </div>
  );
}
