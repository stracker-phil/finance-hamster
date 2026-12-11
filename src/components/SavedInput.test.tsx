import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { SavedInput } from "./SavedInput";

const field = () => screen.getByRole("textbox", { name: "Name" });

describe("SavedInput", () => {
  it("saves the typed text when Return is pressed", async () => {
    const onSave = vi.fn();
    render(<SavedInput id="name" aria-label="Name" value="Desk" onSave={onSave} />);

    await userEvent.type(field(), " lamp{Enter}");

    expect(onSave).toHaveBeenCalledWith("Desk lamp");
    expect(field()).not.toHaveFocus();
  });

  it("saves the typed text when the field is left", async () => {
    const onSave = vi.fn();
    render(<SavedInput id="name" aria-label="Name" value="Desk" onSave={onSave} />);

    await userEvent.type(field(), " lamp");
    await userEvent.tab();

    expect(onSave).toHaveBeenCalledWith("Desk lamp");
  });

  it("brings the saved value back and saves nothing when Escape is pressed after editing", async () => {
    const onSave = vi.fn();
    render(<SavedInput id="name" aria-label="Name" value="Desk" onSave={onSave} />);

    await userEvent.type(field(), " lamp{Escape}");
    await userEvent.tab();

    expect(field()).toHaveValue("Desk");
    expect(onSave).not.toHaveBeenCalled();
  });

  it("keeps the focus and saves nothing when Return confirms an input method's composition", async () => {
    const onSave = vi.fn();
    render(<SavedInput id="name" aria-label="Name" value="Desk" onSave={onSave} />);
    await userEvent.type(field(), " lamp");

    fireEvent.keyDown(field(), { key: "Enter", isComposing: true });

    expect(onSave).not.toHaveBeenCalled();
    expect(field()).toHaveFocus();
  });
});
