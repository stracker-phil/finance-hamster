import { ConfirmHost as BurrowConfirmHost, ConfirmSheet as BurrowConfirmSheet, confirm as ask, type ConfirmSheetProps, type Question } from "@burrow/ui";
import { toAppError } from "../api";
import { useT } from "../i18n";

/** Asks before something is lost, in whichever window mounts `ConfirmHost`; resolves true when the owner
 *  confirms, false on Cancel or Escape. A press beside the sheet leaves it open. A refused `run` shows Rust's
 *  message in the sheet. */
export const confirm = ({ run, ...question }: Omit<Question, "dismissOnScrim" | "run"> & { run?: () => Promise<unknown> }) =>
  ask({
    ...question,
    dismissOnScrim: false,
    run:
      run &&
      (() =>
        run().then(
          () => undefined,
          (e: unknown) => {
            throw new Error(toAppError(e).message);
          },
        )),
  });

/** A confirmation driven by the caller's own state, with Cancel in the window's language. */
export function ConfirmSheet(props: Omit<ConfirmSheetProps, "dismissOnScrim" | "texts">) {
  return <BurrowConfirmSheet {...props} dismissOnScrim={false} texts={{ cancel: useT().components.cancel }} />;
}

/** Shows the question `confirm` asked. */
export function ConfirmHost() {
  const text = useT().components;
  return <BurrowConfirmHost texts={{ cancel: text.cancel, failed: text.somethingWrong }} />;
}
