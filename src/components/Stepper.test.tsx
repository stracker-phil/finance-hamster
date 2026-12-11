import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { installPageKeys } from "@burrow/ui";
import { Stepper } from "./Stepper";

beforeEach(() => installPageKeys());

function stepper(handlers: { onPrevious?: () => void; onNext?: () => void }) {
  render(<Stepper label="Pages" text="3 of 12" width={10} previousLabel="Previous Page" nextLabel="Next Page" {...handlers} />);
  return {
    previous: screen.getByRole<HTMLButtonElement>("button", { name: "Previous Page" }),
    next: screen.getByRole<HTMLButtonElement>("button", { name: "Next Page" }),
  };
}

describe("Stepper", () => {
  it("shows its text between two arrows in a labelled group", () => {
    stepper({ onPrevious: vi.fn(), onNext: vi.fn() });

    const group = screen.getByRole("group", { name: "Pages" });
    expect(within(group).getByText("3 of 12")).toBeTruthy();
    expect(within(group).getAllByRole("button")).toHaveLength(2);
  });

  it("names the key of each arrow in its tooltip", () => {
    const { previous, next } = stepper({ onPrevious: vi.fn(), onNext: vi.fn() });

    expect(previous.title).toBe("Previous Page (←)");
    expect(next.title).toBe("Next Page (→)");
  });

  it("runs the matching step when an arrow is clicked", async () => {
    const onPrevious = vi.fn();
    const onNext = vi.fn();
    const { previous, next } = stepper({ onPrevious, onNext });

    await userEvent.click(previous);
    expect(onPrevious).toHaveBeenCalled();
    expect(onNext).not.toHaveBeenCalled();

    await userEvent.click(next);
    expect(onNext).toHaveBeenCalled();
  });

  it("disables a missing step's arrow but keeps it", async () => {
    const onNext = vi.fn();
    const { previous, next } = stepper({ onNext });

    expect(previous.disabled).toBe(true);
    expect(next.disabled).toBe(false);
    await userEvent.click(previous);
    expect(onNext).not.toHaveBeenCalled();
  });

  describe("keys", () => {
    it.each([
      ["←", "{ArrowLeft}"],
      ["H", "h"],
      ["P", "p"],
    ])("run the previous step on %s", async (_name, key) => {
      const onPrevious = vi.fn();
      const onNext = vi.fn();
      stepper({ onPrevious, onNext });

      await userEvent.keyboard(key);

      expect(onPrevious).toHaveBeenCalledTimes(1);
      expect(onNext).not.toHaveBeenCalled();
    });

    it.each([
      ["→", "{ArrowRight}"],
      ["L", "l"],
      ["N", "n"],
    ])("run the next step on %s", async (_name, key) => {
      const onPrevious = vi.fn();
      const onNext = vi.fn();
      stepper({ onPrevious, onNext });

      await userEvent.keyboard(key);

      expect(onNext).toHaveBeenCalledTimes(1);
      expect(onPrevious).not.toHaveBeenCalled();
    });

    it("leave the keys of a missing step alone", async () => {
      const onPrevious = vi.fn();
      stepper({ onPrevious });
      const seen = vi.fn();
      window.addEventListener("keydown", (e) => seen(e.defaultPrevented), { once: true });

      await userEvent.keyboard("{ArrowRight}");

      expect(seen).toHaveBeenCalledWith(false);
      expect(onPrevious).not.toHaveBeenCalled();
    });

    it("are ignored while typing in a text field", async () => {
      const onPrevious = vi.fn();
      const onNext = vi.fn();
      stepper({ onPrevious, onNext });
      const field = document.body.appendChild(document.createElement("input"));

      field.focus();
      await userEvent.keyboard("hpln{ArrowLeft}{ArrowRight}");

      expect(onPrevious).not.toHaveBeenCalled();
      expect(onNext).not.toHaveBeenCalled();
      field.remove();
    });
  });
});
