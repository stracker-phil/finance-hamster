import { useState } from "react";
import { Palette, ranked, type PaletteRow, type PaletteSection } from "@burrow/ui";
import { api } from "../api";
import { useT } from "../i18n";
import { routeOf } from "../lib/targets";
import { showError } from "../lib/undoToast";
import { useCommands } from "../queries/commands";
import { useElsewhere } from "../queries/year";
import { useStore } from "../state/store";

const close = () => useStore.getState().setPaletteOpen(false);

const matchId = (at: number) => `match-${at}`;

/** ⌘K command palette, ranked by name (ADR 0031), followed by the documents and bank lines the text matches. */
function OpenPalette() {
  const { data: commands = [] } = useCommands();
  const text = useT().shell.palette;
  const [query, setQuery] = useState(() => useStore.getState().paletteQuery);
  const searching = query.trim() !== "";
  const { data = [], isPlaceholderData, isPending } = useElsewhere(query);
  const matches = searching ? data : [];

  const commandRows = ranked(
    commands.filter((c) => c.id !== "palette:open"),
    query,
    (c) => [c.title, c.id],
  ).map((c): PaletteRow => ({ id: c.id, title: c.title, meta: c.shortcut ?? undefined }));
  const matchRows = (lines: boolean) =>
    matches.flatMap((match, at): PaletteRow[] => ((match.target.page === "account") === lines ? [{ id: matchId(at), title: match.label, detail: match.place }] : []));
  const sections: PaletteSection[] = [
    { caption: text.commands, rows: commandRows },
    { caption: text.documents, rows: matchRows(false) },
    { caption: text.lines, rows: matchRows(true) },
  ];

  const run = (row: PaletteRow) => {
    close();
    const match = matches.find((_, at) => matchId(at) === row.id);
    if (match) useStore.getState().navigate(routeOf(match.target));
    else api.runCommand(row.id, "palette").catch(showError);
  };

  return (
    <Palette
      query={query}
      sections={sections}
      loading={searching && (isPlaceholderData || isPending)}
      onQueryChange={setQuery}
      onRun={run}
      runsModifiedReturn
      onClose={close}
      texts={text}
    />
  );
}

export function CommandPalette() {
  const open = useStore((s) => s.paletteOpen);
  return open ? <OpenPalette /> : null;
}
