import { ChevronLeft, ChevronRight } from "lucide-react";
import { usePageKeys } from "../commands/pageKeys";
import { useT } from "../i18n";

/** The keys that step. */
export const STEP_KEYS = { previous: ["ArrowLeft", "H", "P"], next: ["ArrowRight", "L", "N"] };

/** ← or H or P runs `previous`, → or L or N runs `next`, while the page shows; a missing one leaves its keys alone. */
export function useStepKeys(previous?: () => void, next?: () => void) {
  const title = useT().settings.shortcuts.step;
  const keys = (direction: keyof typeof STEP_KEYS, run?: () => void) =>
    run ? STEP_KEYS[direction].map((binding) => ({ id: `step:${direction}:${binding}`, title, defaultBinding: binding, run })) : [];
  usePageKeys([...keys("previous", previous), ...keys("next", next)]);
}

interface Props {
  label: string;
  /** What it stands on, e.g. `2026` or `3 of 12`. */
  text: string;
  /** The text's width in characters, so stepping never moves the arrows. */
  width: number;
  previousLabel: string;
  nextLabel: string;
  /** Missing at the first item: its arrow is disabled but keeps its slot. */
  onPrevious?: () => void;
  onNext?: () => void;
}

/** `‹ text ›`: steps to the neighbouring item, by its arrows or by `useStepKeys`. */
export function Stepper({ label, text, width, previousLabel, nextLabel, onPrevious, onNext }: Props) {
  useStepKeys(onPrevious, onNext);
  return (
    <div className="stepper" role="group" aria-label={label}>
      <button className="icon-btn" disabled={!onPrevious} aria-label={previousLabel} title={`${previousLabel} (←)`} onClick={onPrevious}>
        <ChevronLeft size={14} />
      </button>
      <span className="stepper__text" style={{ minWidth: `${width}ch` }}>
        {text}
      </span>
      <button className="icon-btn" disabled={!onNext} aria-label={nextLabel} title={`${nextLabel} (→)`} onClick={onNext}>
        <ChevronRight size={14} />
      </button>
    </div>
  );
}
