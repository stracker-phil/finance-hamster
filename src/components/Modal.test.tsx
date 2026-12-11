import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useStore } from "../state/store";
import { MenuHost, PopUpButton } from "./menu";
import { Modal } from "./Modal";

function SheetWithPopUp() {
  const [open, setOpen] = useState(true);
  const [value, setValue] = useState("a");
  return (
    <>
      {open && (
        <Modal onClose={() => setOpen(false)} labelledBy="title">
          <h2 id="title">Sheet</h2>
          <label htmlFor="letter">Letter</label>
          <PopUpButton
            id="letter"
            value={value}
            onChange={setValue}
            options={[
              { value: "a", label: "Alpha" },
              { value: "b", label: "Beta" },
            ]}
          />
        </Modal>
      )}
      <MenuHost />
    </>
  );
}

beforeEach(() => {
  useStore.setState({ menu: null });
});

function renderModal(props: { dismissOnScrim?: boolean } = {}) {
  const onClose = vi.fn();
  render(
    <Modal onClose={onClose} labelledBy="title" {...props}>
      <h2 id="title">Sheet</h2>
      <input aria-label="Name" />
    </Modal>,
  );
  return { onClose, scrim: screen.getByRole("dialog").parentElement! };
}

describe("Modal", () => {
  it("renders its sheet with the sheet and scroller classes", () => {
    renderModal();

    expect([...screen.getByRole("dialog").classList]).toEqual(["sheet", "scroller"]);
  });

  it("adds the className it is given after the sheet and scroller classes", () => {
    render(
      <Modal onClose={() => {}} labelledBy="title" className="sheet--narrow">
        <h2 id="title">Sheet</h2>
      </Modal>,
    );

    expect([...screen.getByRole("dialog").classList]).toEqual(["sheet", "scroller", "sheet--narrow"]);
  });

  it("stays open when the scrim is pressed by default", async () => {
    const { onClose, scrim } = renderModal();

    await userEvent.pointer({ keys: "[MouseLeft>]", target: scrim });

    expect(onClose).not.toHaveBeenCalled();
  });

  it("closes when the scrim is pressed with dismissOnScrim", async () => {
    const { onClose, scrim } = renderModal({ dismissOnScrim: true });

    await userEvent.pointer({ keys: "[MouseLeft>]", target: scrim });

    expect(onClose).toHaveBeenCalled();
  });

  it("stays open when the sheet itself is pressed with dismissOnScrim", async () => {
    const { onClose } = renderModal({ dismissOnScrim: true });

    await userEvent.click(screen.getByLabelText("Name"));

    expect(onClose).not.toHaveBeenCalled();
  });

  it.each([false, true])("closes on Escape with dismissOnScrim %s", async (dismissOnScrim) => {
    const { onClose } = renderModal({ dismissOnScrim });

    await userEvent.keyboard("{Escape}");

    expect(onClose).toHaveBeenCalled();
  });

  it("lets Escape close an open pop-up menu first and the sheet on the next press", async () => {
    render(<SheetWithPopUp />);
    await userEvent.click(screen.getByRole("button", { name: "Letter" }));
    expect(screen.getByRole("menu")).toBeTruthy();

    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).toBeNull();
    expect(screen.getByRole("dialog", { name: "Sheet" })).toBeTruthy();

    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
