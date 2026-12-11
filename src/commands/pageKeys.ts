import { useEffect } from "react";
import { chordLabel, registerPageCommands, registerPageScope, type PageCommand, type PageScope } from "@burrow/ui";
import { useT } from "../i18n";

/** Offers `commands` while the component shows, with their fixed keys (`defaultBinding`); Burrow's page keys run
 *  them by `keyVerdict`. In `scope` they win a key the window's own commands have too. */
export function usePageKeys(commands: readonly PageCommand[], scope?: PageScope) {
  useEffect(() => {
    if (scope) registerPageScope(scope);
    return registerPageCommands(scope ? commands.map((command) => ({ ...command, scope: scope.id })) : commands);
  });
}

const optionBinding = (index: number) => `Alt+${index + 1}`;

/** How Settings → Shortcuts shows the option keys. */
export const OPTION_KEYS_LABEL = `${chordLabel(optionBinding(0))}–${chordLabel(optionBinding(8))}`;

/** A segmented control's tooltips naming the ⌥1–⌥9 key that picks each option. */
export function optionKeyTitles<T extends string>(options: readonly T[], labels: Record<T, string>): Record<T, string> {
  return Object.fromEntries(options.map((option, i) => [option, `${labels[option]} (${chordLabel(optionBinding(i))})`])) as Record<T, string>;
}

/** ⌥1 to ⌥9 pick an option of the page's main choice by its position, through the same `choose` a click runs. */
export function useOptionDigits(count: number, choose: (index: number) => void, active = true) {
  const title = useT().settings.shortcuts.options;
  const shown = active ? Math.min(count, 9) : 0;
  usePageKeys(Array.from({ length: shown }, (_, i) => ({ id: `option:${i + 1}`, title, defaultBinding: optionBinding(i), run: () => choose(i) })));
}
