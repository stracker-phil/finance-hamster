import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { setLanguage } from "../i18n";
import { CheckMark } from "./CheckMark";

describe("CheckMark", () => {
  it.each([
    ["same", "Same as before"],
    ["up", "Higher than before"],
    ["down", "Lower than before"],
    ["odd", "Doesn't fit Brutto"],
  ] as const)("shows the %s check as an image labelled with its meaning and note, the note as tooltip", (check, meaning) => {
    render(<CheckMark check={check} note="The 12 payslips add up to 21,000.00" />);

    const mark = screen.getByRole("img", { name: `${meaning}: The 12 payslips add up to 21,000.00` });
    expect(mark.getAttribute("title")).toBe("The 12 payslips add up to 21,000.00");
    expect(mark.querySelector("svg")).not.toBeNull();
  });

  it("is an empty slot without a role when there is no check", () => {
    const { container } = render(<CheckMark check={null} note="" />);

    expect(screen.queryByRole("img")).toBeNull();
    expect(container.firstElementChild?.querySelector("svg")).toBeNull();
    expect(container.firstElementChild?.getAttribute("title")).toBeNull();
  });

  it("names the check in German", () => {
    setLanguage("de");

    render(<CheckMark check="odd" note="Summe 21.000,00" />);

    expect(screen.getByRole("img", { name: "Passt nicht zum Brutto: Summe 21.000,00" })).toBeTruthy();
  });
});
