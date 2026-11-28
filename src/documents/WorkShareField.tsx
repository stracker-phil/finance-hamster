import { useId, useState } from "react";
import { PopUpButton } from "../components/menu";
import { useT } from "../i18n";

/** 10 % to 100 % in steps of ten, plus an older value between them. */
function shareOptions(share: number) {
  const steps = Array.from({ length: 10 }, (_, i) => (i + 1) * 10);
  const values = steps.includes(share) ? steps : [...steps, share].sort((a, b) => a - b);
  return values.map((value) => ({ value, label: `${value} %` }));
}

/** The item's usual work share as a switch; switched off, the share is picked from a list. */
export function WorkShareField({ share, defaultShare, error, onSave }: { share: number; defaultShare: number; error?: string; onSave: (value: string) => void }) {
  const id = useId();
  const text = useT().documents.form;
  // Off stays off while picking, even when the pick equals the default.
  const [custom, setCustom] = useState(share !== defaultShare);
  const toggle = (standard: boolean) => {
    setCustom(!standard);
    if (standard) onSave(String(defaultShare));
  };
  return (
    <div className="anv-result__share">
      <div className="anv-result__row">
        <label htmlFor={`${id}-standard`}>{text.standardUse(defaultShare)}</label>
        <input id={`${id}-standard`} type="checkbox" className="switch" role="switch" checked={!custom} onChange={(e) => toggle(e.target.checked)} />
      </div>
      {custom && (
        <div className="anv-result__row anv-result__custom">
          <label htmlFor={`${id}-share`}>{text.workShare}</label>
          <PopUpButton id={`${id}-share`} value={share} options={shareOptions(share)} onChange={(value) => onSave(String(value))} />
        </div>
      )}
      {error && (
        <span className="form-field__error" role="alert">
          {error}
        </span>
      )}
    </div>
  );
}
