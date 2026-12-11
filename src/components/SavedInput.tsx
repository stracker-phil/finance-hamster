import { useDraft, type FieldCommit } from "@burrow/ui";

/** A text field that saves on leaving it or on Return, which leaves it; Escape brings the saved value back. */
export function SavedInput({ id, value, onSave, className, ...props }: { id: string; value: string; onSave: FieldCommit<string> } & Omit<React.InputHTMLAttributes<HTMLInputElement>, "value" | "onChange">) {
  const draft = useDraft({ value, onCommit: onSave });
  return (
    <input
      id={id}
      className={className ? `input ${className}` : "input"}
      value={draft.text}
      onChange={draft.onChange}
      onBlur={draft.onBlur}
      onKeyDown={(e) => {
        // WebKit reports the key press that ends a composition with `isComposing` false and key code 229.
        if (e.key === "Enter" && !e.nativeEvent.isComposing && e.nativeEvent.keyCode !== 229) e.currentTarget.blur();
        else draft.onKeyDown(e);
      }}
      {...props}
    />
  );
}
