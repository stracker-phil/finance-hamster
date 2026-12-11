import { MenuHost as BurrowMenuHost } from "@burrow/ui";
import { useT } from "../i18n";

/** Shows the menu `openMenu` asked for, named in the window's language when its opener gives no name. */
export function MenuHost() {
  return <BurrowMenuHost texts={{ menu: useT().components.menu }} />;
}
