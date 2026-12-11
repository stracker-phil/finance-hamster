import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { installPageKeys } from "@burrow/ui";
import { YearStepper } from "./YearStepper";

beforeEach(() => installPageKeys());

function stepper(year: number, years: number[], onChange = vi.fn()) {
  render(<YearStepper year={year} years={years} label="Year" previousLabel="Previous Year" nextLabel="Next Year" onChange={onChange} />);
  return {
    onChange,
    previous: screen.getByRole<HTMLButtonElement>("button", { name: "Previous Year" }),
    next: screen.getByRole<HTMLButtonElement>("button", { name: "Next Year" }),
  };
}

describe("YearStepper", () => {
  it("shows the year between its two arrows in a labelled group", () => {
    stepper(2026, [2025, 2026, 2027]);

    const group = screen.getByRole("group", { name: "Year" });
    expect(within(group).getByText("2026")).toBeTruthy();
    expect(within(group).getAllByRole("button")).toHaveLength(2);
  });

  it("steps to the year before and the year after", async () => {
    const { previous, next, onChange } = stepper(2026, [2025, 2026, 2027]);

    await userEvent.click(previous);
    await userEvent.click(next);

    expect(onChange.mock.calls).toEqual([[2025], [2027]]);
  });

  it("skips the gaps in its years", async () => {
    const { previous, next, onChange } = stepper(2026, [2020, 2023, 2026, 2029, 2031]);

    await userEvent.click(previous);
    await userEvent.click(next);

    expect(onChange.mock.calls).toEqual([[2023], [2029]]);
  });

  it("steps from a year that is not in its list to its neighbours", async () => {
    const { previous, next, onChange } = stepper(2026, [2024, 2028]);

    await userEvent.click(previous);
    await userEvent.click(next);

    expect(onChange.mock.calls).toEqual([[2024], [2028]]);
  });

  it("disables the previous arrow at the oldest year but keeps it", async () => {
    const { previous, next, onChange } = stepper(2025, [2025, 2026]);

    expect(previous.disabled).toBe(true);
    expect(next.disabled).toBe(false);
    await userEvent.click(previous);
    expect(onChange).not.toHaveBeenCalled();
  });

  it("disables the next arrow at the newest year but keeps it", async () => {
    const { previous, next, onChange } = stepper(2026, [2025, 2026]);

    expect(next.disabled).toBe(true);
    expect(previous.disabled).toBe(false);
    await userEvent.click(next);
    expect(onChange).not.toHaveBeenCalled();
  });

  it("disables both arrows when its year is the only one", () => {
    const { previous, next } = stepper(2026, [2026]);

    expect(previous.disabled).toBe(true);
    expect(next.disabled).toBe(true);
  });

  it("names the key of each arrow in its tooltip", () => {
    const { previous, next } = stepper(2026, [2025, 2026, 2027]);

    expect(previous.title).toBe("Previous Year (←)");
    expect(next.title).toBe("Next Year (→)");
  });

  describe("keys", () => {
    it.each([
      ["←", "{ArrowLeft}"],
      ["H", "h"],
      ["P", "p"],
    ])("steps to the previous year on %s", async (_name, key) => {
      const { onChange } = stepper(2026, [2024, 2026, 2027]);

      await userEvent.keyboard(key);

      expect(onChange.mock.calls).toEqual([[2024]]);
    });

    it.each([
      ["→", "{ArrowRight}"],
      ["L", "l"],
      ["N", "n"],
    ])("steps to the next year on %s", async (_name, key) => {
      const { onChange } = stepper(2026, [2024, 2026, 2027]);

      await userEvent.keyboard(key);

      expect(onChange.mock.calls).toEqual([[2027]]);
    });

    it.each([
      ["oldest", 2025, [2025, 2026], "{ArrowLeft}hp"],
      ["newest", 2026, [2025, 2026], "{ArrowRight}ln"],
    ])("does not step past the %s year", async (_name, year, years, keys) => {
      const { onChange } = stepper(year, years);

      await userEvent.keyboard(keys);

      expect(onChange).not.toHaveBeenCalled();
    });

    it("does not step while typing in a text field", async () => {
      const { onChange } = stepper(2026, [2025, 2026, 2027]);
      const field = document.body.appendChild(document.createElement("input"));

      field.focus();
      await userEvent.keyboard("hpln{ArrowLeft}{ArrowRight}");

      expect(onChange).not.toHaveBeenCalled();
      field.remove();
    });
  });
});
