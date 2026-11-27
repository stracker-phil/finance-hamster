import { useId } from "react";
import { api, type OtherEdit } from "../api";
import { SavedInput } from "../components/SavedInput";
import { PopUpButton } from "../components/menu";
import { DetailLayout } from "../documents/DetailLayout";
import { useT } from "../i18n";
import { FieldError, NoteField, useFieldSave } from "../lib/fieldSave";
import { showError, undoToast } from "../lib/undoToast";
import { useOther } from "../queries/others";
import { useStore } from "../state/store";
import { EmptyPage } from "./EmptyPage";
import { useOneAtATime } from "../lib/oneAtATime";

const FIELDS = ["other.title", "other.date"];

/** Any other PDF: over most of the page, with its title, date and note in the sidebar. */
export function OtherPage({ otherId }: { otherId: string }) {
  const id = useId();
  const { data: doc, isError } = useOther(otherId);
  const { errors, save } = useFieldSave((change: OtherEdit) => api.otherEdit(otherId, change), FIELDS);
  const text = useT().payslips;
  const titles = useT().shell.titles;
  const once = useOneAtATime();
  if (isError) return <EmptyPage title={text.otherMissingTitle} text={text.missingText} />;
  const remove = () => {
    once(() =>
      api
        .otherDelete(otherId)
        .then((label) => {
          undoToast(label);
          useStore.getState().leave({ forget: true });
        })
        .catch(showError),
    );
  };
  return (
    <DetailLayout source={{ kind: "other", id: otherId }} label={doc?.title ?? titles.other}>
      {doc && (
        <div className="other-form">
          <label htmlFor={`${id}-title`}>{text.otherTitle}</label>
          <SavedInput id={`${id}-title`} value={doc.title} onSave={(value) => save({ field: "title", text: value })} />
          <FieldError message={errors["other.title"]} />
          <label htmlFor={`${id}-date`}>{text.otherDate}</label>
          <SavedInput id={`${id}-date`} type="date" value={doc.date} onSave={(value) => save({ field: "date", value })} />
          <FieldError message={errors["other.date"]} />
          <label htmlFor={`${id}-export`}>{text.otherExport}</label>
          <PopUpButton
            id={`${id}-export`}
            value={doc.exportYear ?? 0}
            options={[{ value: 0, label: text.otherExportNone }, ...doc.exportYears.map((year) => ({ value: year, label: text.otherExportYear(year) }))]}
            onChange={(year) => save({ field: "exportYear", year: year === 0 ? null : year })}
          />
          <span>{text.note}</span>
          <NoteField value={doc.note} label={text.note} onSave={(value) => save({ field: "note", text: value })} />
          <div className="detail__actions">
            <button type="button" className="link-btn" onClick={remove}>
              {text.otherDelete}
            </button>
          </div>
        </div>
      )}
    </DetailLayout>
  );
}
