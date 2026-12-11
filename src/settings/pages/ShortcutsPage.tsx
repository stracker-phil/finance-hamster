import { useState } from "react";
import { chordLabel, Group, matching, Row, SettingsFilter, ShortcutsPage as BurrowShortcutsPage, type ShortcutItem } from "@burrow/ui";
import { api, toAppError } from "../../api";
import { OPTION_KEYS_LABEL } from "../../commands/pageKeys";
import { STEP_KEYS } from "../../components/Stepper";
import { useCommands } from "../../queries/commands";
import { CONFIRM_KEY, KEYS, PLAN_KEYS, SKIP_KEY } from "../../review/choices";
import { LEAVE_KEY, ROW_KEYS } from "../../shell/useWindowKeys";
import { useT, type Messages } from "../../i18n";
import { showError } from "../../lib/undoToast";

const labels = (keys: readonly string[]) => keys.map(chordLabel).join(" ");
const pair = (a: readonly string[], b: readonly string[]) => `${labels(a)} / ${labels(b)}`;

/** Single keys that work without a modifier, from the code that answers them; they are printed on the controls
 *  they press, so they stay fixed (ADR 0046). */
const pageKeys = (text: Messages["settings"]["shortcuts"]) => [
  {
    page: text.everyPage,
    anchor: "page-keys",
    keys: [
      { label: text.leave, keys: chordLabel(LEAVE_KEY) },
      { label: text.rows, keys: pair(ROW_KEYS.next, ROW_KEYS.previous) },
      { label: text.step, keys: pair(STEP_KEYS.previous, STEP_KEYS.next) },
      { label: text.options, keys: OPTION_KEYS_LABEL },
    ],
  },
  {
    page: text.reviewPage,
    anchor: "review-keys",
    keys: [
      { label: text.reviewChoices, keys: labels(Object.values(KEYS)) },
      { label: text.planChoices, keys: labels(Object.values(PLAN_KEYS)) },
      { label: text.confirm, keys: chordLabel(CONFIRM_KEY) },
      { label: text.skip, keys: SKIP_KEY },
    ],
  },
];

/** Rust's reason a command can never have the key, shown on its row. */
const refuse = (item: ShortcutItem, binding: string) =>
  api.keybindingCheck(item.id, binding).then(
    () => undefined,
    (e: unknown) => toAppError(e).message,
  );

/** Saves in one step: a key taken from other commands moves, the default is a reset, null removes it. */
function save(item: ShortcutItem, binding: string | null, takenFrom: string[]) {
  let call: Promise<void>;
  if (binding === null) call = api.keybindingSet(item.id, null);
  else if (takenFrom.length > 0) call = api.keybindingReassign(item.id, binding);
  else if (binding === item.defaultBinding) call = api.keybindingReset(item.id);
  else call = api.keybindingSet(item.id, binding);
  call.catch(showError);
}

const pauseMenuKeys = (recording: boolean) => void api.menuKeysPause(recording).catch(showError);

export function ShortcutsPage() {
  const { data } = useCommands();
  const text = useT().settings.shortcuts;
  const [query, setQuery] = useState("");
  const commands: ShortcutItem[] = matching(data ?? [], query, (c) => [c.title, c.id]).map((c) => ({
    id: c.id,
    title: c.title,
    binding: c.binding,
    defaultBinding: c.defaultBinding,
  }));
  const holders = (item: ShortcutItem, binding: string) =>
    (data ?? []).filter((c) => c.id !== item.id && chordLabel(c.binding) === chordLabel(binding)).map((c) => ({ id: c.id, title: c.title }));
  const fixed = pageKeys(text)
    .map((group) => ({ ...group, keys: matching(group.keys, query, (k) => [k.label, k.keys]) }))
    .filter((group) => group.keys.length > 0);
  return (
    <>
      <SettingsFilter value={query} onChange={setQuery} label={text.filter} placeholder={text.filterPlaceholder} />
      {data && (
        <BurrowShortcutsPage
          groups={[{ id: "commands", title: text.everyWindow, rows: commands }]}
          holders={holders}
          refuse={refuse}
          onChange={save}
          onRecordingChange={pauseMenuKeys}
          filter={false}
          texts={{ ...text, noResults: text.noMatch(query) }}
        />
      )}
      {fixed.map((group) => (
        <Group key={group.anchor} title={group.page} anchor={group.anchor}>
          {group.keys.map((k) => (
            <Row key={k.label} label={k.label}>
              <span className="keycap">{k.keys}</span>
            </Row>
          ))}
        </Group>
      ))}
    </>
  );
}
