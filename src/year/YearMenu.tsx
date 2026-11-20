import { useState } from "react";
import { MoreHorizontal } from "lucide-react";
import { openMenu, useMenuOpenOn, type MenuEntry } from "../components/menu";
import { useT } from "../i18n";
import { chooseCategories, exportYear, openArchive, openLog, openRuleset, openSnapshot, reopen, startClose } from "./yearActions";

export function YearMenu({ year, archived, closed }: { year: number; archived: number; closed: boolean }) {
  const [button, setButton] = useState<HTMLButtonElement | null>(null);
  const open = useMenuOpenOn(button);
  const text = useT().year.menu;
  const show = () => {
    if (!button) return;
    const entries: MenuEntry[] = [
      { text: text.categories, run: () => chooseCategories(year) },
      { text: text.log, run: () => openLog(year) },
      { text: text.archive, hint: String(archived), run: () => openArchive(year) },
      { text: text.export, run: () => exportYear(year) },
      { text: text.ruleset, run: () => openRuleset(year) },
      "separator",
      ...(closed
        ? [
            { text: text.snapshot, run: () => openSnapshot(year) },
            { text: text.reopen, run: () => void reopen(year) },
          ]
        : [{ text: text.close, run: () => startClose(year) }]),
    ];
    openMenu(entries, button, text.title(year));
  };
  return (
    <div className="year-menu">
      <button ref={setButton} className="icon-btn" aria-label={text.more} aria-haspopup="menu" aria-expanded={open} onClick={show}>
        <MoreHorizontal size={16} />
      </button>
    </div>
  );
}
