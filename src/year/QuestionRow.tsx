import { api, type QuestionView } from "../api";
import { useDraftText } from "../components/SavedInput";
import { useFieldSave } from "../lib/fieldSave";

/** One of the year's questions; a typed answer wins over what the monthly payslips give (ADR 0063), and only an
 *  answer from the annual payslip is read-only (ADR 0066). An error takes the hint's place, so nothing moves. */
export function QuestionRow({ year, question }: { year: number; question: QuestionView }) {
  const path = `answer.${question.id}`;
  const { errors, save } = useFieldSave((value: string) => api.yearAnswer(year, question.id, value), [path]);
  const { text, setText, commit } = useDraftText(question.value, save);
  const error = errors[path];
  const hint = error ?? question.source ?? question.help;
  return (
    <div className="year-line">
      <span className={question.answered ? "year-dot year-dot--done" : "year-dot"} />
      <span className="year-line__text">
        {question.label}
        {hint && (
          <span className="add-doc__hint year-line__help" role={error ? "alert" : undefined}>
            {hint}
          </span>
        )}
      </span>
      <label className={question.answered ? "year-answer" : "year-answer year-answer--empty"}>
        <input
          value={text}
          placeholder={question.placeholder}
          inputMode={question.wholeNumber ? "numeric" : "decimal"}
          aria-label={question.label}
          aria-invalid={!!error}
          readOnly={question.readOnly}
          onChange={(e) => setText(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.nativeEvent.isComposing) e.currentTarget.blur();
          }}
        />
        {question.unit && <span>{question.unit}</span>}
      </label>
    </div>
  );
}
