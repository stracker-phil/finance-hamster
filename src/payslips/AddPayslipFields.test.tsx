import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { useStore } from "../state/store";
import { choose, popUpOptions, popUpValue, withMenus } from "../test/popup";
import { payslipsYear } from "../test/payslips";
import { renderWithQuery } from "../test/renderWithQuery";
import { AddPayslipFields } from "./AddPayslipFields";

const mocked = vi.mocked(api, true);

const addButton = () => screen.getByRole<HTMLButtonElement>("button", { name: "Add Payslip" });

async function show(year = payslipsYear(), guess: [number, number] | null = null) {
  mocked.payslipGuess.mockResolvedValue(guess);
  mocked.payslipsYear.mockResolvedValue(year);
  renderWithQuery(withMenus(<AddPayslipFields token="add-1" onCancel={vi.fn()} />));
  await waitFor(() => expect(popUpValue("Month")).not.toBe(""));
  await waitFor(() => expect(mocked.payslipGuess).toHaveBeenCalled());
}

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ toasts: [] });
  mocked.listTaxYears.mockResolvedValue([{ year: 2026, state: "open", ruleset: "2026 v1" }]);
});

describe("AddPayslipFields", () => {
  describe("the tax year", () => {
    it("is the newest open year and offers the open years only", async () => {
      mocked.listTaxYears.mockResolvedValue([
        { year: 2027, state: "open", ruleset: "2027 v1" },
        { year: 2026, state: "open", ruleset: "2026 v1" },
        { year: 2025, state: "closed", ruleset: "2025 v1" },
      ]);
      await show();

      expect(popUpValue("Tax year")).toBe("2027");
      expect(await popUpOptions(userEvent, "Tax year")).toEqual(["2027", "2026"]);
    });

    it("disables Add Payslip while no tax year is open", async () => {
      mocked.listTaxYears.mockResolvedValue([{ year: 2025, state: "closed", ruleset: "2025 v1" }]);
      mocked.payslipGuess.mockResolvedValue(null);
      renderWithQuery(withMenus(<AddPayslipFields token="add-1" onCancel={vi.fn()} />));

      await waitFor(() => expect(mocked.listTaxYears).toHaveBeenCalled());
      await waitFor(() => expect(mocked.payslipGuess).toHaveBeenCalled());
      expect(addButton().disabled).toBe(true);
    });
  });

  describe("the month", () => {
    it("is the first month without a payslip when the PDF names none", async () => {
      await show(payslipsYear({ filled: { 1: {}, 2: {}, 3: {} } }));

      expect(popUpValue("Month")).toBe("April");
      expect(addButton().disabled).toBe(false);
    });

    it("is the first month without a payslip even when an earlier one is the gap", async () => {
      await show(payslipsYear({ filled: { 1: {}, 3: {} } }));

      expect(popUpValue("Month")).toBe("February");
    });

    it("is the month the PDF names, even when another month is still free", async () => {
      await show(payslipsYear({ filled: { 1: {} } }), [2026, 7]);

      await screen.findByText("from the PDF");
      expect(popUpValue("Month")).toBe("July");
    });
  });

  describe("a month that already has a payslip", () => {
    it("says so and disables Add Payslip", async () => {
      await show(payslipsYear({ filled: { 7: {} } }), [2026, 7]);

      expect((await screen.findByRole("alert")).textContent).toMatch(/July 2026 already has a payslip/);
      expect(addButton().disabled).toBe(true);
    });

    it("clears the note and enables Add Payslip when a free month is chosen", async () => {
      await show(payslipsYear({ filled: { 7: {} } }), [2026, 7]);

      await choose(userEvent, "Month", "August");

      await waitFor(() => expect(addButton().disabled).toBe(false));
      expect(screen.queryByRole("alert")).toBeNull();
    });
  });
});
