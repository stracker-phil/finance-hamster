import { useCallback, useEffect, useRef } from "react";
import { api } from "../../api";
import { PdfPreview } from "../../components/PdfPreview";
import { showError } from "../../lib/undoToast";
import { useYearNotes } from "../../queries/year";
import { useT } from "../../i18n";
import { NotesEditor } from "./NotesEditor";

const SAVE_DELAY_MS = 800;
/** Steady typing still saves this often. */
const SAVE_MAX_WAIT_MS = 5000;

/** Saves the notes a moment after typing stops, on `flush` and when the editor goes away. `outside` is Rust's text
 *  when it isn't what this editor sent, such as after an undo. */
function useNotesSave(year: number, saved: string) {
  const sent = useRef(saved);
  const pending = useRef<{ text: string; timer: number; since: number } | null>(null);
  const flush = useCallback(() => {
    const next = pending.current;
    if (!next) return;
    window.clearTimeout(next.timer);
    pending.current = null;
    if (next.text === sent.current) return;
    sent.current = next.text;
    api.yearNotesSave(year, next.text).catch(showError);
  }, [year]);
  useEffect(() => flush, [flush]);
  const change = (value: string) => {
    const since = pending.current?.since ?? Date.now();
    if (pending.current) window.clearTimeout(pending.current.timer);
    pending.current = { text: value, timer: 0, since };
    if (Date.now() - since >= SAVE_MAX_WAIT_MS) flush();
    else pending.current.timer = window.setTimeout(flush, SAVE_DELAY_MS);
  };
  return { change, flush, outside: saved === sent.current ? undefined : saved };
}

function OpenNotes({ year, saved }: { year: number; saved: string }) {
  const text = useT().year.notes;
  const { change, flush, outside } = useNotesSave(year, saved);
  return (
    <>
      <NotesEditor initial={saved} outside={outside} label={text.label(year)} hint={text.placeholder} breakLabel={text.coverBreak} onChange={change} onBlur={flush} />
      <p className="add-doc__hint year-notes__shortcuts">{text.shortcuts}</p>
    </>
  );
}

/** The tax year's notes (ADR 0100): Markdown while the year is open; once closed, the PDF its closing kept. */
export function YearNotesView({ year }: { year: number }) {
  const { data } = useYearNotes(year);
  const text = useT().year.notes;
  if (!data) return null;
  if (!data.closed) return <OpenNotes key={year} year={year} saved={data.text} />;
  if (!data.archived) return <p className="add-doc__hint">{text.closedEmpty}</p>;
  return (
    <section className="year-notes__archived" aria-label={text.label(year)}>
      <p className="add-doc__hint">{text.closedText}</p>
      <PdfPreview source={{ kind: "year_notes", id: String(year) }} />
    </section>
  );
}
