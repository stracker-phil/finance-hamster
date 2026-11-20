import { useStore } from "../state/store";
import { CategoriesSheet } from "./CategorySwitches";
import { CloseYearSheet } from "./CloseYearSheet";

/** The tax year sheet the year menu, the menu bar or the palette opened. */
export function YearSheetHost() {
  const sheet = useStore((s) => s.yearSheet);
  const close = () => useStore.getState().setYearSheet(null);
  if (!sheet) return null;
  return sheet.kind === "close" ? <CloseYearSheet year={sheet.year} onClose={close} /> : <CategoriesSheet year={sheet.year} onClose={close} />;
}
