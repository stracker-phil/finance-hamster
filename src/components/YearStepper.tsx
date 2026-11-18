import { Stepper, useStepKeys } from "./Stepper";

interface Props {
  year: number;
  /** The years it can step to, oldest first. */
  years: number[];
  label: string;
  previousLabel: string;
  nextLabel: string;
  onChange: (year: number) => void;
}

/** The steps to the years before and after `year` in `years` (any order); undefined where there is none. */
function steps(year: number, years: number[], onChange: (year: number) => void) {
  const previous = Math.max(...years.filter((y) => y < year));
  const next = Math.min(...years.filter((y) => y > year));
  return {
    onPrevious: Number.isFinite(previous) ? () => onChange(previous) : undefined,
    onNext: Number.isFinite(next) ? () => onChange(next) : undefined,
  };
}

/** The step keys of `Stepper` for a page that steps through years without showing the stepper. */
export function useYearKeys(year: number, years: number[], onChange: (year: number) => void) {
  const { onPrevious, onNext } = steps(year, years, onChange);
  useStepKeys(onPrevious, onNext);
}

/** `‹ 2026 ›`: steps to the neighbouring year in `years`. */
export function YearStepper({ year, years, onChange, ...labels }: Props) {
  return <Stepper {...labels} text={String(year)} width={4} {...steps(year, years, onChange)} />;
}
