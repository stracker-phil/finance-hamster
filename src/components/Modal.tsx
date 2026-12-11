import { Modal as BurrowModal, type ModalProps } from "@burrow/ui";

/** Burrow's sheet, kept open on a press beside it unless the sheet asks otherwise: a sheet holds input worth keeping. */
export function Modal({ dismissOnScrim = false, ...props }: ModalProps) {
  return <BurrowModal dismissOnScrim={dismissOnScrim} {...props} />;
}
