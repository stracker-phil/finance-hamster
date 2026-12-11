import { Toasts as BurrowToasts } from "@burrow/ui";
import { useT } from "../i18n";

/** The window's toast stack in its language. */
export function Toasts() {
  const { somethingWrong, details, hideDetails, dismiss } = useT().components;
  return <BurrowToasts texts={{ somethingWrong, details, hideDetails, dismiss }} />;
}
