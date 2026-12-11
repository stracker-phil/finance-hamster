/** `SegmentedControl`'s `options` and `labels` from choices that carry their label (Rust's option lists). */
export function segmentsOf<T extends string>(choices: readonly { value: T; label: string }[]): { options: T[]; labels: Record<T, string> } {
  return {
    options: choices.map((choice) => choice.value),
    labels: Object.fromEntries(choices.map((choice) => [choice.value, choice.label])) as Record<T, string>,
  };
}
