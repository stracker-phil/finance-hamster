import { render, screen, waitFor } from "@testing-library/react";
import { shownToasts } from "@burrow/ui";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { questionView } from "../test/year";
import { QuestionRow } from "./QuestionRow";

const mocked = vi.mocked(api, true);

const show = (patch: Parameters<typeof questionView>[0] = {}) => render(<QuestionRow year={2026} question={questionView(patch)} />);
const input = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Days worked from home" });

beforeEach(() => {
  vi.clearAllMocks();
  mocked.yearAnswer.mockResolvedValue(null);
});

describe("QuestionRow", () => {
  it("shows the label, help, unit and the current answer", () => {
    show({ value: "42", answered: true });

    expect(screen.getByText("Count whole days")).toBeTruthy();
    expect(screen.getByText("days")).toBeTruthy();
    expect(input().value).toBe("42");
  });

  it("shows the source in place of the help and stays editable", async () => {
    show({ source: "From your payslips · as of July", value: "122", answered: true });
    expect(screen.getByText("From your payslips · as of July")).toBeTruthy();
    expect(screen.queryByText("Count whole days")).toBeNull();
    expect(input().readOnly).toBe(false);

    await userEvent.clear(input());
    await userEvent.type(input(), "130{Enter}");

    expect(mocked.yearAnswer).toHaveBeenCalledWith(2026, "commute", "130");
  });

  describe("an answer the annual payslip gives", () => {
    it("is read-only: typing changes nothing and leaving the field saves nothing", async () => {
      show({ value: "122", answered: true, readOnly: true, source: "From your annual payslip" });
      expect(screen.getByText("From your annual payslip")).toBeTruthy();
      expect(input().readOnly).toBe(true);

      await userEvent.type(input(), "5{Enter}");
      await userEvent.tab();

      expect(input().value).toBe("122");
      expect(mocked.yearAnswer).not.toHaveBeenCalled();
    });
  });

  it("shows what an empty field stands for as its placeholder", () => {
    show({ placeholder: "118" });

    expect(input().placeholder).toBe("118");
  });

  it.each([
    [true, "numeric"],
    [false, "decimal"],
  ])("uses the input mode for wholeNumber %s: %s", (wholeNumber, mode) => {
    show({ wholeNumber });

    expect(input().inputMode).toBe(mode);
  });

  it("saves the typed answer on blur and on Enter", async () => {
    show();

    await userEvent.type(input(), "42");
    await userEvent.tab();
    await userEvent.clear(input());
    await userEvent.type(input(), "17{Enter}");

    expect(mocked.yearAnswer).toHaveBeenNthCalledWith(1, 2026, "commute", "42");
    expect(mocked.yearAnswer).toHaveBeenNthCalledWith(2, 2026, "commute", "17");
  });

  it("brings the saved answer back and saves nothing when Escape is pressed after editing", async () => {
    show({ value: "42", answered: true });

    await userEvent.type(input(), "5{Escape}");
    await userEvent.tab();

    expect(input().value).toBe("42");
    expect(mocked.yearAnswer).not.toHaveBeenCalled();
  });

  it("saves nothing when the answer is left unchanged", async () => {
    show({ value: "42", answered: true });

    await userEvent.click(input());
    await userEvent.tab();

    expect(mocked.yearAnswer).not.toHaveBeenCalled();
  });

  it("says what changed with Undo when Rust returns a label", async () => {
    mocked.yearAnswer.mockResolvedValue("Answer Days worked from home");
    show();

    await userEvent.type(input(), "42{Enter}");

    await waitFor(() => expect(shownToasts()).toHaveLength(1));
    expect(shownToasts()[0]).toMatchObject({ kind: "success", message: "Answer Days worked from home", action: { label: "Undo" } });
  });

  describe("a refused answer", () => {
    beforeEach(() => {
      mocked.yearAnswer.mockRejectedValue({
        kind: "invalid_input",
        message: "answer.commute: A whole number from 0 to 366",
        code: null,
        field: { path: "answer.commute", message: "A whole number from 0 to 366" },
      });
    });

    it("replaces the hint with the message and keeps the typed text, with no toast", async () => {
      show();

      await userEvent.type(input(), "400{Enter}");

      const alert = await screen.findByRole("alert");
      expect(alert.textContent).toBe("A whole number from 0 to 366");
      expect(screen.queryByText("Count whole days")).toBeNull();
      expect(input().value).toBe("400");
      expect(input().getAttribute("aria-invalid")).toBe("true");
      expect(shownToasts()).toEqual([]);
    });

    it("brings the saved answer and the hint back when Escape is pressed", async () => {
      show({ value: "42", answered: true });
      await userEvent.clear(input());
      await userEvent.type(input(), "400{Enter}");
      await screen.findByRole("alert");

      await userEvent.click(input());
      await userEvent.keyboard("{Escape}");

      expect(input().value).toBe("42");
      await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
      expect(screen.getByText("Count whole days")).toBeTruthy();
    });

    it("brings the hint back once a later save succeeds", async () => {
      mocked.yearAnswer.mockRejectedValueOnce({ kind: "invalid_input", message: "A whole number from 0 to 366", code: null });
      mocked.yearAnswer.mockResolvedValue(null);
      show();
      await userEvent.type(input(), "400{Enter}");
      await screen.findByRole("alert");

      await userEvent.clear(input());
      await userEvent.type(input(), "40{Enter}");

      await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
      expect(screen.getByText("Count whole days")).toBeTruthy();
    });
  });

  it("shows any other failure as the message under the field too, without a toast", async () => {
    mocked.yearAnswer.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
    show();

    await userEvent.type(input(), "42{Enter}");

    expect((await screen.findByRole("alert")).textContent).toBe("Disk full");
    expect(input().value).toBe("42");
    expect(shownToasts()).toEqual([]);
  });
});
