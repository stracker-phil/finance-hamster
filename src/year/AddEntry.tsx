import { useState } from "react";
import { FileText } from "lucide-react";
import { api, toAppError, type EvidenceChoice, type KennzahlView, type NewEntry } from "../api";
import { addDocumentFor } from "../documents/addFlow";
import { useYearPage } from "../queries/year";
import { useStore } from "../state/store";
import { showError, undoToast } from "../lib/undoToast";
import { useT } from "../i18n";

type EntryTarget = Pick<KennzahlView, "key" | "kz" | "label" | "add"> & { rate?: string | null };

/** The inline row that adds an amount or a trip to a Kennzahl, dated as the year page says. */
export function AddEntry({ year, item, onDone }: { year: number; item: EntryTarget; onDone: () => void }) {
  const trip = item.add === "trip";
  const entryDate = useYearPage(year, useStore((s) => s.filter)).data?.entryDate ?? "";
  const [date, setDate] = useState(entryDate);
  const [text, setText] = useState("");
  const [value, setValue] = useState("");
  const [evidence, setEvidence] = useState<EvidenceChoice | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const words = useT().year.entry;

  const entry = (): NewEntry =>
    trip ? { kind: "trip", itemKey: item.key, date, km: value, text } : { kind: "amount", itemKey: item.key, date, amount: value, text, evidence: evidence?.token ?? null };

  const add = () => {
    if (busy) return;
    setBusy(true);
    api
      .yearEntryAdd(year, entry())
      .then((label) => {
        undoToast(label);
        onDone();
      })
      .catch((e: unknown) => {
        const failure = toAppError(e);
        setError(failure.field?.message ?? failure.message);
        setBusy(false);
      });
  };
  const choose = () => {
    api
      .yearEvidenceChoose()
      .then((chosen) => {
        if (chosen) setEvidence(chosen);
      })
      .catch(showError);
  };
  const onKey = (e: React.KeyboardEvent) => {
    // Return on a button presses that button; its click does the rest.
    if (e.nativeEvent.isComposing) return;
    if (e.key === "Enter" && !(e.target instanceof HTMLButtonElement)) add();
    if (e.key === "Escape") onDone();
  };

  return (
    <div className="entry-add" role="group" aria-label={trip ? words.addTrip(item.label) : words.addAmount(item.label)}>
      <div className="entry-add__row" onKeyDown={onKey}>
        <span className="year-dot year-dot--accent" />
        <input type="date" className="field entry-add__date" aria-label={words.date} value={date} onChange={(e) => setDate(e.target.value)} />
        <input
          className="field entry-add__text"
          aria-label={trip ? words.destination : words.note}
          placeholder={trip ? words.destinationPlaceholder : words.notePlaceholder}
          value={text}
          autoFocus
          onChange={(e) => setText(e.target.value)}
        />
        <input className="field entry-add__value" aria-label={trip ? words.km : words.amount} placeholder={trip ? words.kmPlaceholder : "€"} inputMode={trip ? "numeric" : "decimal"} value={value} onChange={(e) => setValue(e.target.value)} />
        {trip ? (
          <span className="add-doc__hint entry-add__rate">{item.rate}</span>
        ) : (
          <button className="btn btn--small entry-add__pdf" onClick={choose} title={evidence?.fileName}>
            <FileText size={13} />
            {evidence?.fileName ?? words.pdf}
          </button>
        )}
        <button className="btn btn--small btn--primary" onClick={add} disabled={busy}>
          {words.add}
        </button>
      </div>
      <div className={error ? "add-doc__hint entry-add__note entry-add__note--error" : "add-doc__hint entry-add__note"} role={error ? "alert" : undefined}>
        {error ?? (trip ? words.tripHint : words.amountHint)}
      </div>
    </div>
  );
}

/** The "+ Add" button in a Kennzahl's head: a document opens the add flow, an amount or a trip the inline row. */
export function AddButton({ item, adding, onToggle }: { item: KennzahlView; adding: boolean; onToggle: () => void }) {
  const text = useT().year.entry;
  if (!item.add || item.reported) return null;
  const label = { document: text.document, amount: text.amountKind, trip: text.trip }[item.add];
  const click = () => {
    if (item.add === "document") addDocumentFor(item.key);
    else onToggle();
  };
  return (
    <button className="link-btn kennzahl__add" aria-expanded={item.add === "document" ? undefined : adding} onClick={click}>
      + {label}
    </button>
  );
}
