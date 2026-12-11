import { ConfirmHost as BurrowConfirmHost, ConfirmSheet as BurrowConfirmSheet, confirm as ask, type ConfirmSheetProps, type Question } from "@burrow/ui";
import { useT } from "../i18n";

/** Asks before something is lost, in whichever window mounts `ConfirmHost`; resolves true when the owner
 *  confirms, false on Cancel or Escape. A press beside the sheet leaves it open. */
export const confirm = (question: Omit<Question, "dismissOnScrim">) => ask({ ...question, dismissOnScrim: false });

/** A confirmation driven by the caller's own state, with Cancel in the window's language. */
export function ConfirmSheet(props: Omit<ConfirmSheetProps, "dismissOnScrim" | "texts">) {
  return <BurrowConfirmSheet {...props} dismissOnScrim={false} texts={{ cancel: useT().components.cancel }} />;
}

/** Shows the question `confirm` asked. */
export function ConfirmHost() {
  return <BurrowConfirmHost texts={{ cancel: useT().components.cancel }} />;
}
