import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type PayslipCheck } from "../api";
import { useStore } from "../state/store";
import { payslipField, payslipView } from "../test/payslips";
import { PayslipForm } from "./PayslipForm";

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ toasts: [] });
  vi.mocked(api, true).payslipEdit.mockResolvedValue(null);
});

describe("PayslipForm", () => {
  it("shows a field's hint next to its label", () => {
    render(<PayslipForm payslip={payslipView({ amounts: [payslipField({ name: "gross", label: "Gross pay", hint: "Line 210" })] })} />);

    expect(screen.getByText("Line 210")).toBeTruthy();
    expect(screen.getByLabelText(/Gross pay/)).toBeTruthy();
  });

  it("leaves out the hint of a field whose hint is empty, so the label stands alone", () => {
    render(<PayslipForm payslip={payslipView({ amounts: [payslipField({ name: "net", label: "Net pay (netto)", hint: "" })] })} />);

    const label = screen.getByText("Net pay (netto)");
    expect(label.tagName).toBe("LABEL");
    expect(label.childElementCount).toBe(0);
  });

  describe("heading", () => {
    it("shows the view's heading above the fields", () => {
      render(<PayslipForm payslip={payslipView({ heading: "Custom heading" })} />);

      expect(screen.getByRole("heading", { name: "Custom heading" })).toBeTruthy();
      expect(screen.queryByRole("heading", { name: "This month" })).toBeNull();
    });

    it("renders an annual payslip's three amounts under This year, with no Net or Payout field", () => {
      const annual = payslipView({
        month: 13,
        heading: "This year",
        amounts: [
          payslipField({ name: "gross", label: "Gross pay" }),
          payslipField({ name: "social", label: "Social security" }),
          payslipField({ name: "tax", label: "Income tax" }),
        ],
      });
      render(<PayslipForm payslip={annual} />);

      expect(screen.getByRole("heading", { name: "This year" })).toBeTruthy();
      expect(screen.getByLabelText(/Gross pay/)).toBeTruthy();
      expect(screen.getByLabelText(/Social security/)).toBeTruthy();
      expect(screen.getByLabelText(/Income tax/)).toBeTruthy();
      expect(screen.queryByLabelText(/Net pay/)).toBeNull();
      expect(screen.queryByLabelText(/Payout/)).toBeNull();
    });
  });

  describe("home office days", () => {
    it("shows the hint from the view next to the field's label", () => {
      render(<PayslipForm payslip={payslipView({ homeOfficeDays: "12", homeOfficeHint: "Printed in the footer" })} />);

      expect(screen.getByText("Printed in the footer")).toBeTruthy();
      expect(screen.getByLabelText<HTMLInputElement>(/^Home office days/).value).toBe("12");
    });

    it("sits under the This month heading, with no Year to date heading", () => {
      render(<PayslipForm payslip={payslipView()} />);

      expect(screen.getByRole("heading", { name: "This month" })).toBeTruthy();
      expect(screen.queryByRole("heading", { name: "Year to date" })).toBeNull();
    });

    it("sends the typed days as a homeOfficeDays edit on blur", async () => {
      render(<PayslipForm payslip={payslipView()} />);

      await userEvent.type(screen.getByLabelText(/^Home office days/), "8");
      await userEvent.tab();

      expect(vi.mocked(api, true).payslipEdit).toHaveBeenCalledWith("ps-7", { field: "homeOfficeDays", value: "8" });
    });
  });

  describe("field order", () => {
    it("puts the home office days before the amounts", () => {
      render(<PayslipForm payslip={payslipView()} />);

      const inputs = screen.getAllByRole("textbox");
      expect(inputs[0]).toBe(screen.getByLabelText(/^Home office days/));
      expect(inputs[1]).toBe(screen.getByLabelText(/Gross pay/));
    });
  });

  describe("check mark", () => {
    const withCheck = (check: PayslipCheck | null, checkNote = "") => payslipView({ amounts: [payslipField({ name: "gross", label: "Gross pay", hint: "", value: "3.000,00", check, checkNote })] });

    it.each([
      ["same", "Same as before"],
      ["up", "Higher than before"],
      ["down", "Lower than before"],
      ["odd", "Doesn't fit Brutto"],
    ] as const)("shows the %s mark with the note as its label and tooltip", (check, meaning) => {
      render(<PayslipForm payslip={withCheck(check, "May 3.000,00 · June 3.000,00")} />);

      const mark = screen.getByRole("img", { name: `${meaning}: May 3.000,00 · June 3.000,00` });
      expect(mark.getAttribute("title")).toBe("May 3.000,00 · June 3.000,00");
    });

    it("shows no mark when there is nothing to compare with", () => {
      render(<PayslipForm payslip={withCheck(null)} />);

      expect(screen.queryByRole("img")).toBeNull();
    });

    it.each([
      ["a check", "up" as const],
      ["no check", null],
    ])("keeps the slot beside the input with %s, so the input does not move", (_name, check) => {
      render(<PayslipForm payslip={withCheck(check, "note")} />);

      const wrapper = screen.getByLabelText(/Gross pay/).parentElement;
      expect(wrapper?.querySelector(".payslip-check")).not.toBeNull();
    });
  });

  describe("saving an amount", () => {
    it("sends the typed value as an amount edit on blur and offers Undo with the change's label", async () => {
      vi.mocked(api, true).payslipEdit.mockResolvedValue("Edit Payslip July 2026");
      render(<PayslipForm payslip={payslipView({ amounts: [payslipField({ name: "gross", label: "Gross pay", hint: "" })] })} />);

      await userEvent.type(screen.getByLabelText("Gross pay"), "3000");
      await userEvent.tab();

      expect(vi.mocked(api, true).payslipEdit).toHaveBeenCalledWith("ps-7", { field: "amount", name: "gross", value: "3000" });
      await vi.waitFor(() => expect(useStore.getState().toasts.at(-1)).toMatchObject({ kind: "success", message: "Edit Payslip July 2026", action: { label: "Undo" } }));
    });

    it("shows a refusal that names the field under it and keeps the typed text", async () => {
      vi.mocked(api, true).payslipEdit.mockRejectedValue({ kind: "invalid_input", message: "Invalid input", code: null, field: { path: "payslip.gross", message: "Enter an amount" } });
      render(<PayslipForm payslip={payslipView({ amounts: [payslipField({ name: "gross", label: "Gross pay", hint: "" })] })} />);

      await userEvent.type(screen.getByLabelText("Gross pay"), "abc");
      await userEvent.tab();

      expect((await screen.findByRole("alert")).textContent).toBe("Enter an amount");
      expect(screen.getByLabelText<HTMLInputElement>("Gross pay").value).toBe("abc");
      expect(useStore.getState().toasts).toEqual([]);
    });

    it("toasts an error that names no field", async () => {
      vi.mocked(api, true).payslipEdit.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      render(<PayslipForm payslip={payslipView({ amounts: [payslipField({ name: "gross", label: "Gross pay", hint: "" })] })} />);

      await userEvent.type(screen.getByLabelText("Gross pay"), "3000");
      await userEvent.tab();

      await vi.waitFor(() => expect(useStore.getState().toasts.at(-1)).toMatchObject({ kind: "error", message: "Disk full" }));
      expect(screen.queryByRole("alert")).toBeNull();
    });
  });

  describe("placeholder", () => {
    it("shows the field's placeholder in an empty input", () => {
      render(<PayslipForm payslip={payslipView({ amounts: [payslipField({ name: "net", label: "Net pay", hint: "", value: "", placeholder: "2,100.00" })] })} />);

      const input = screen.getByRole<HTMLInputElement>("textbox", { name: "Net pay" });
      expect(input.placeholder).toBe("2,100.00");
      expect(input.value).toBe("");
    });

    it("shows the value of a filled field", () => {
      render(<PayslipForm payslip={payslipView({ amounts: [payslipField({ name: "net", label: "Net pay", hint: "", value: "2.050,00", placeholder: "2,100.00" })] })} />);

      expect(screen.getByRole<HTMLInputElement>("textbox", { name: "Net pay" }).value).toBe("2.050,00");
    });
  });
});
