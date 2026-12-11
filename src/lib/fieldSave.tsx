import { useAutoGrow } from "@burrow/ui";
import { useEffect, useRef, useState } from "react";
import { toAppError } from "../api";
import { showError, undoToast } from "./undoToast";

/** Sends one change: a change says what changed, with Undo; Rust's refusal of a field in `shown` is returned,
 *  any other error is a toast. */
function sendChange(call: Promise<string | null>, shown: readonly string[]): Promise<{ path: string; message: string } | null> {
  return call.then(
    (label) => {
      if (label) undoToast(label);
      return null;
    },
    (e: unknown) => {
      const field = toAppError(e).field;
      if (field && shown.includes(field.path)) return field;
      showError(e);
      return null;
    },
  );
}

/** Saves one field at a time, the same way in every form: an error for a field in `shown` waits under that field
 *  (the text stays as typed), any other error is a toast. */
export function useFieldSave<C>(send: (change: C) => Promise<string | null>, shown: readonly string[]) {
  const [errors, setErrors] = useState<Record<string, string>>({});
  const save = (change: C) => {
    void sendChange(send(change), shown).then((refused) => setErrors(refused ? { [refused.path]: refused.message } : {}));
  };
  return { errors, save };
}

/** Saves a single field (`useDraft`'s commit): any refusal is the message under it, so the typed text stays to fix
 *  or to undo with Esc. */
export const commitField = (call: Promise<string | null>): Promise<string | null> =>
  call.then(
    (label) => {
      if (label) undoToast(label);
      return null;
    },
    (e: unknown) => {
      const error = toAppError(e);
      return error.field?.message ?? error.message;
    },
  );

/** Rust's refusal of a setting as the message under its field; nothing once saved. */
export const refusalOf = (call: Promise<unknown>): Promise<string | null> =>
  call.then(
    () => null,
    (e: unknown) => toAppError(e).message,
  );

/** The line under a field for its error, reserved so nothing moves when one appears. */
export function FieldError({ message }: { message?: string }) {
  return (
    <div className="form-field__error" role={message ? "alert" : undefined}>
      {message ?? ""}
    </div>
  );
}

/** A note that grows with its text and saves on leaving it; it follows the stored value when that changes. */
export function NoteField({ value, label, onSave }: { value: string; label: string; onSave: (text: string) => void }) {
  const [text, setText] = useState(value);
  useEffect(() => setText(value), [value]);
  const ref = useRef<HTMLTextAreaElement>(null);
  useAutoGrow(ref, text);
  return (
    <textarea
      ref={ref}
      className="input note-field"
      rows={2}
      aria-label={label}
      value={text}
      onChange={(e) => setText(e.target.value)}
      onBlur={() => {
        if (text !== value) onSave(text);
      }}
    />
  );
}
