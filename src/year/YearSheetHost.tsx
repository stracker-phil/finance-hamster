import { useStore } from "../state/store";
import { CategoriesSheet } from "./CategorySwitches";
import { CloseYearSheet } from "./CloseYearSheet";
import { ExportSheet } from "./ExportSheet";

const SHEETS = { close: CloseYearSheet, categories: CategoriesSheet, export: ExportSheet };

/** The tax year sheet the year menu, the menu bar or the palette opened. */
export function YearSheetHost() {
  const sheet = useStore((s) => s.yearSheet);
  const close = () => useStore.getState().setYearSheet(null);
  if (!sheet) return null;
  const Sheet = SHEETS[sheet.kind];
  return <Sheet year={sheet.year} onClose={close} />;
}
