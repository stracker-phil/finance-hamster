import { useDraft } from "@burrow/ui";
import { api, type QuestionView } from "../api";
import { commitField } from "../lib/fieldSave";

/** One of the year's questions; a typed answer wins over what the monthly payslips give (ADR 0063), and only an
 *  answer from the annual payslip is read-only (ADR 0067). An error takes the hint's place, so nothing moves. */
export function QuestionRow({ year, question }: { year: number; question: QuestionView }) {
  const draft = useDraft({ value: question.value, onCommit: (value) => commitField(api.yearAnswer(year, question.id, value), `answer.${question.id}`) });
  const error = draft.error;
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
          value={draft.text}
          placeholder={question.placeholder}
          inputMode={question.wholeNumber ? "numeric" : "decimal"}
          aria-label={question.label}
          aria-invalid={!!error}
          readOnly={question.readOnly}
          onChange={draft.onChange}
          onBlur={draft.onBlur}
          onKeyDown={draft.onKeyDown}
        />
        {question.unit && <span>{question.unit}</span>}
      </label>
    </div>
  );
}
