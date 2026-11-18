import { useEffect, useRef, useState } from "react";
import { toAppError } from "../api";
import { useDraftText } from "../components/SavedInput";
import { showError, undoToast } from "./undoToast";

/** Saves one field at a time, the same way in every form: a change says what changed, with Undo; an error for a
 *  field in `shown` waits under that field (the text stays as typed), any other error is a toast. */
export function useFieldSave<C>(send: (change: C) => Promise<string | null>, shown: readonly string[]) {
  const [errors, setErrors] = useState<Record<string, string>>({});
  const save = (change: C) => {
    send(change)
      .then((label) => {
        setErrors({});
        if (label) undoToast(label);
      })
      .catch((e: unknown) => {
        const field = toAppError(e).field;
        if (field && shown.includes(field.path)) setErrors({ [field.path]: field.message });
        else showError(e);
      });
  };
  return { errors, save };
}

/** The line under a field for its error, reserved so nothing moves when one appears. */
export function FieldError({ message }: { message?: string }) {
  return (
    <div className="form-field__error" role={message ? "alert" : undefined}>
      {message ?? ""}
    </div>
  );
}

/** A note that grows with its text and saves on leaving it. */
export function NoteField({ value, label, onSave }: { value: string; label: string; onSave: (text: string) => void }) {
  const { text, setText, commit } = useDraftText(value, onSave);
  const ref = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    const area = ref.current;
    if (!area) return;
    area.style.height = "auto";
    area.style.height = `${area.scrollHeight}px`;
  }, [text]);
  return <textarea ref={ref} className="field note-field" rows={2} aria-label={label} value={text} onChange={(e) => setText(e.target.value)} onBlur={commit} />;
}
