import { render, screen, waitFor } from "@testing-library/react";
import { shownToasts } from "@burrow/ui";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type StandingView } from "../api";
import { HOME } from "../state/route";
import { useStore } from "../state/store";
import { answerQuestion, mountConfirmHost, openQuestion } from "../test/confirm";
import { documentView } from "../test/documents";
import { StandingInvoice } from "./StandingInvoice";

const mocked = vi.mocked(api, true);
const renderStanding = (standing: StandingView) => render(<StandingInvoice doc={documentView({ standing })} />);

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ route: HOME, back: [], forward: [] });
});

describe("StandingInvoice", () => {
  it("renders nothing for an invoice that neither continues nor has other years", () => {
    const { container } = renderStanding({ nextYear: null, others: [] });

    expect(container.textContent).toBe("");
  });

  it("lists the other years and opens a year's document when it is clicked", async () => {
    renderStanding({ nextYear: null, others: [{ id: "doc-2", year: 2025 }, { id: "doc-3", year: 2027 }] });

    expect(screen.getByText(/Standing invoice, also in/)).toBeTruthy();
    expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["2025", "2027"]);
    await userEvent.click(screen.getByRole("button", { name: "2027" }));

    expect(useStore.getState().route).toMatchObject({ page: "document", documentId: "doc-3" });
  });

  it("offers Continue in the next year even without other years", () => {
    renderStanding({ nextYear: 2027, others: [] });

    expect(screen.getByRole("button", { name: "Continue in 2027…" })).toBeTruthy();
    expect(screen.queryByText(/Standing invoice, also in/)).toBeNull();
  });

  it("offers no Continue button when the next year already has a copy", () => {
    renderStanding({ nextYear: null, others: [{ id: "doc-3", year: 2027 }] });

    expect(screen.queryByRole("button", { name: /Continue in/ })).toBeNull();
  });

  describe("Continue", () => {
    beforeEach(() => {
      mountConfirmHost();
    });

    it("asks first and runs the step only once confirmed", async () => {
      renderStanding({ nextYear: 2027, others: [] });

      await userEvent.click(screen.getByRole("button", { name: "Continue in 2027…" }));

      await waitFor(() => expect(openQuestion()).toMatchObject({ title: "Continue this invoice in 2027?", action: "Continue in 2027" }));
      expect(mocked.documentContinue).not.toHaveBeenCalled();

      answerQuestion(true);

      await vi.waitFor(() => expect(mocked.documentContinue).toHaveBeenCalledWith("doc-1"));
      await vi.waitFor(() => expect(useStore.getState().route).toMatchObject({ page: "document", documentId: "doc-2027" }));
    });

    it("runs nothing when the question is cancelled", async () => {
      renderStanding({ nextYear: 2027, others: [] });

      await userEvent.click(screen.getByRole("button", { name: "Continue in 2027…" }));
      await waitFor(() => expect(openQuestion()).not.toBeNull());
      answerQuestion(false);

      await waitFor(() => expect(openQuestion()).toBeNull());
      expect(mocked.documentContinue).not.toHaveBeenCalled();
      expect(shownToasts()).toEqual([]);
    });
  });
});
