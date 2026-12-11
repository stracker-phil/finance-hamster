import { fireEvent, render, screen, within } from "@testing-library/react";
import { ConfirmHost } from "../components/ConfirmSheet";

/** Mounts the host that shows `confirm()`'s questions, as each window does. */
export const mountConfirmHost = () => render(<ConfirmHost />);

/** The question on screen, as the owner reads it; null while none is open. */
export function openQuestion() {
  const sheet = screen.queryByRole("alertdialog");
  if (!sheet) return null;
  const buttons = within(sheet).getAllByRole("button");
  const action = buttons[buttons.length - 1];
  return {
    title: within(sheet).getByRole("heading").textContent,
    text: sheet.querySelector("p")?.textContent ?? null,
    action: action.textContent,
    safe: action.classList.contains("btn--primary"),
  };
}

/** Presses the open question's action, or Cancel. */
export function answerQuestion(confirmed: boolean) {
  const sheet = screen.getByRole("alertdialog");
  const buttons = within(sheet).getAllByRole("button");
  fireEvent.click(confirmed ? buttons[buttons.length - 1] : buttons[0]);
}
