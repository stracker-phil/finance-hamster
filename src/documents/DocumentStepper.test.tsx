import { installPageKeys } from "@burrow/ui";
import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type Target } from "../api";
import { useDetailTitle } from "../queries/neighbours";
import { useEvents } from "../queries/useEvents";
import { pdfSourceOf, type Route } from "../state/route";
import { useStore, type Visit } from "../state/store";
import { events } from "../test/apiMock";
import { documentView, otherView } from "../test/documents";
import { renderWithQuery as render } from "../test/renderWithQuery";
import { DocumentStepper, originOf } from "./DocumentStepper";

const mocked = vi.mocked(api, true);

const doc = (id: string, year = 2026): Target => ({ page: "document", documentId: id, year });
const docs = (...ids: string[]) => ids.map((id) => doc(id));
const visit = (route: Route, filter = "jan"): Visit => ({ route, filter, scroll: 0 });

const current: Route = { page: "document", documentId: "doc-2", year: 2026 };
const list = visit({ page: "year", year: 2026 }, "");

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ route: current, back: [list], forward: [] });
  mocked.pdfSequence.mockResolvedValue(docs("doc-1", "doc-2", "doc-3"));
  mocked.documentView.mockImplementation(async (id) => documentView({ id, title: `Title of ${id}` }));
  return installPageKeys();
});

const previous = () => screen.getByRole<HTMLButtonElement>("button", { name: "Previous Document" });
const next = () => screen.getByRole<HTMLButtonElement>("button", { name: "Next Document" });
const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

function Host() {
  const route = useStore((s) => s.route);
  const title = useDetailTitle(pdfSourceOf(route));
  useEvents();
  return (
    <>
      <DocumentStepper route={route} />
      <h2>{title}</h2>
    </>
  );
}

const show = () => render(<Host />);

const dataChanged = async () => {
  await waitFor(() => expect(events.listening("data_changed")).toBeGreaterThan(0));
  await act(async () => events.emit("data_changed", { tables: ["documents"] }));
  await settle();
};

describe("originOf", () => {
  it.each<[string, Route, Visit, { year: number | null; query: string; byMonth: boolean }]>([
    ["a document from Documents", { page: "document", documentId: "d", year: null }, visit({ page: "documents" }), { year: null, query: "jan", byMonth: false }],
    ["a payslip from Documents", { page: "payslip", payslipId: "p" }, visit({ page: "documents", tab: "payslips" }), { year: null, query: "jan", byMonth: false }],
    ["a statement from Documents", { page: "statement", statementId: "s" }, visit({ page: "documents", tab: "statements" }), { year: null, query: "jan", byMonth: false }],
    ["an other document from Documents", { page: "other", otherId: "o" }, visit({ page: "documents", tab: "other" }), { year: null, query: "jan", byMonth: false }],
    ["a document of a year from that year's page", { page: "document", documentId: "d", year: 2026 }, visit({ page: "year", year: 2026 }), { year: 2026, query: "jan", byMonth: false }],
    ["a document of a year from that year's categories", { page: "document", documentId: "d", year: 2026 }, visit({ page: "year", year: 2026, view: "categories" }), { year: 2026, query: "jan", byMonth: false }],
    ["a document of a year from that year's months", { page: "document", documentId: "d", year: 2026 }, visit({ page: "year", year: 2026, view: "months" }), { year: 2026, query: "jan", byMonth: true }],
  ])("keeps the filter of the list %s", (_name, route, from, origin) => {
    expect(originOf(route, from)).toEqual(origin);
  });

  it.each<[string, Route, Visit | undefined, { year: number | null }]>([
    ["there is no visit before", { page: "document", documentId: "d", year: 2026 }, undefined, { year: 2026 }],
    ["the visit before is Today", { page: "payslip", payslipId: "p" }, visit({ page: "today" }), { year: null }],
    ["a document of a year follows another year's page", { page: "document", documentId: "d", year: 2026 }, visit({ page: "year", year: 2025, view: "months" }), { year: 2026 }],
    ["a document of a year follows Documents", { page: "document", documentId: "d", year: 2026 }, visit({ page: "documents" }), { year: 2026 }],
    ["a document without a year follows a year page", { page: "document", documentId: "d", year: null }, visit({ page: "year", year: 2026, view: "months" }), { year: null }],
  ])("drops the filter and the month order when %s", (_name, route, from, origin) => {
    expect(originOf(route, from)).toEqual({ ...origin, query: "", byMonth: false });
  });
});

describe("DocumentStepper", () => {
  it("asks for the sequence of its kind, in the year and with the filter and order of the list it was opened from", async () => {
    useStore.setState({ back: [visit({ page: "year", year: 2026, view: "months" }, "cloud")] });

    show();

    await waitFor(() => expect(mocked.pdfSequence).toHaveBeenCalledWith("document", 2026, "cloud", true));
  });

  it("asks for an unfiltered sequence of a payslip opened from the Documents tab without a filter", async () => {
    useStore.setState({ route: { page: "payslip", payslipId: "ps-1" }, back: [visit({ page: "documents", tab: "payslips" }, "")] });

    show();

    await waitFor(() => expect(mocked.pdfSequence).toHaveBeenCalledWith("payslip", null, "", false));
  });

  it("shows the position in the sequence once it is known", async () => {
    show();

    expect(await screen.findByText("2 of 3")).toBeTruthy();
    expect(screen.getByRole("group", { name: "Documents" })).toBeTruthy();
    expect(previous().disabled).toBe(false);
    expect(next().disabled).toBe(false);
  });

  it("shows both arrows disabled and no position while the sequence is loading", () => {
    mocked.pdfSequence.mockReturnValue(new Promise(() => {}));

    show();

    expect(previous().disabled).toBe(true);
    expect(next().disabled).toBe(true);
    expect(screen.getByRole("group", { name: "Documents" }).textContent).toBe("");
  });

  it("shows no position and both arrows disabled when the document is not in the sequence", async () => {
    mocked.pdfSequence.mockResolvedValue(docs("doc-8", "doc-9"));

    show();

    await settle();
    expect(previous().disabled).toBe(true);
    expect(next().disabled).toBe(true);
    expect(screen.getByRole("group", { name: "Documents" }).textContent).toBe("");
  });

  it.each<[string, Route, Target[], Route]>([
    ["a document, keeping its year", { page: "document", documentId: "doc-1", year: 2026 }, [doc("doc-1"), doc("doc-2")], { page: "document", documentId: "doc-2", year: 2026 }],
    [
      "a payslip",
      { page: "payslip", payslipId: "ps-1" },
      [
        { page: "payslip", payslipId: "ps-1" },
        { page: "payslip", payslipId: "ps-2" },
      ],
      { page: "payslip", payslipId: "ps-2" },
    ],
    [
      "a statement",
      { page: "statement", statementId: "st-1" },
      [
        { page: "statement", statementId: "st-1" },
        { page: "statement", statementId: "st-2" },
      ],
      { page: "statement", statementId: "st-2" },
    ],
    [
      "an other document",
      { page: "other", otherId: "other-1" },
      [
        { page: "other", otherId: "other-1" },
        { page: "other", otherId: "other-2" },
      ],
      { page: "other", otherId: "other-2" },
    ],
  ])("replaces the route with the next neighbour's page for %s", async (_name, route, sequence, expected) => {
    useStore.setState({ route });
    mocked.pdfSequence.mockResolvedValue(sequence);
    show();
    await waitFor(() => expect(next().disabled).toBe(false));

    await userEvent.click(next());

    expect(useStore.getState().route).toEqual(expected);
  });

  it("replaces the route with the previous neighbour's page when its arrow is clicked", async () => {
    show();
    await waitFor(() => expect(previous().disabled).toBe(false));

    await userEvent.click(previous());

    expect(useStore.getState().route).toEqual({ page: "document", documentId: "doc-1", year: 2026 });
    expect(await screen.findByText("1 of 3")).toBeTruthy();
  });

  it("keeps the history unchanged so leaving still returns to the list", async () => {
    show();
    await waitFor(() => expect(next().disabled).toBe(false));

    await userEvent.click(next());

    expect(useStore.getState().back).toEqual([list]);
    expect(useStore.getState().forward).toEqual([]);
  });

  describe("keys", () => {
    it.each(["h", "p", "{ArrowLeft}"])("steps to the previous document on %s", async (key) => {
      show();
      await waitFor(() => expect(previous().disabled).toBe(false));

      await userEvent.keyboard(key);

      expect(useStore.getState().route).toEqual({ page: "document", documentId: "doc-1", year: 2026 });
    });

    it.each(["l", "n", "{ArrowRight}"])("steps to the next document on %s", async (key) => {
      show();
      await waitFor(() => expect(next().disabled).toBe(false));

      await userEvent.keyboard(key);

      expect(useStore.getState().route).toEqual({ page: "document", documentId: "doc-3", year: 2026 });
    });

    it("leaves the previous keys alone at the first document", async () => {
      useStore.setState({ route: { page: "document", documentId: "doc-1", year: 2026 } });
      show();
      await waitFor(() => expect(next().disabled).toBe(false));

      await userEvent.keyboard("h{ArrowLeft}");

      expect(previous().disabled).toBe(true);
      expect(useStore.getState().route).toEqual({ page: "document", documentId: "doc-1", year: 2026 });
    });

    it("leaves the next keys alone at the last document", async () => {
      useStore.setState({ route: { page: "document", documentId: "doc-3", year: 2026 } });
      show();
      await waitFor(() => expect(previous().disabled).toBe(false));

      await userEvent.keyboard("l{ArrowRight}");

      expect(next().disabled).toBe(true);
      expect(useStore.getState().route).toEqual({ page: "document", documentId: "doc-3", year: 2026 });
    });
  });

  describe("stepping on", () => {
    it("moves two places on two quick steps", async () => {
      useStore.setState({ route: { page: "document", documentId: "doc-1", year: 2026 } });
      mocked.pdfSequence.mockResolvedValue(docs("doc-1", "doc-2", "doc-3", "doc-4"));
      show();
      await waitFor(() => expect(next().disabled).toBe(false));
      const button = next();

      act(() => {
        button.click();
        button.click();
      });

      expect(useStore.getState().route).toEqual({ page: "document", documentId: "doc-3", year: 2026 });
      expect(await screen.findByText("3 of 4")).toBeTruthy();
    });

    it("does not read the sequence again after a step", async () => {
      show();
      await waitFor(() => expect(next().disabled).toBe(false));
      mocked.pdfSequence.mockResolvedValue(docs("doc-2"));

      await userEvent.click(next());
      await settle();

      expect(screen.getByText("3 of 3")).toBeTruthy();
      expect(next().disabled).toBe(true);
      expect(previous().disabled).toBe(false);
    });

    it("keeps its place when a document leaves the list after a data change", async () => {
      show();
      await waitFor(() => expect(next().disabled).toBe(false));
      await userEvent.click(next());
      expect(await screen.findByText("3 of 3")).toBeTruthy();
      mocked.pdfSequence.mockResolvedValue(docs("doc-1", "doc-3"));

      await dataChanged();

      expect(screen.getByText("3 of 3")).toBeTruthy();
      await userEvent.click(previous());
      expect(useStore.getState().route).toEqual({ page: "document", documentId: "doc-2", year: 2026 });
      expect(await screen.findByText("2 of 3")).toBeTruthy();
    });

    it("keeps the sequence the page was entered with when the list changes meanwhile", async () => {
      show();
      expect(await screen.findByText("2 of 3")).toBeTruthy();
      mocked.pdfSequence.mockResolvedValue(docs("doc-9", "doc-2"));

      await dataChanged();

      expect(screen.getByText("2 of 3")).toBeTruthy();
      expect(next().disabled).toBe(false);
    });

    it("has the neighbours' detail views loaded, so their title shows at once when stepped to", async () => {
      useStore.setState({ route: { page: "document", documentId: "doc-1", year: 2026 } });
      show();
      expect(await screen.findByText("1 of 3")).toBeTruthy();
      await settle();

      fireEvent.click(next());
      expect(screen.getByRole("heading", { name: "Title of doc-2" })).toBeTruthy();
      await settle();
      fireEvent.click(next());

      expect(screen.getByRole("heading", { name: "Title of doc-3" })).toBeTruthy();
    });

    it("loads the next neighbour's detail view of another kind of PDF as well", async () => {
      useStore.setState({ route: { page: "other", otherId: "other-1" } });
      mocked.pdfSequence.mockResolvedValue([
        { page: "other", otherId: "other-1" },
        { page: "other", otherId: "other-2" },
      ]);
      mocked.otherView.mockImplementation(async (id) => otherView({ id, title: `Lease ${id}` }));
      show();
      expect(await screen.findByText("1 of 2")).toBeTruthy();
      await settle();

      fireEvent.click(next());

      expect(screen.getByRole("heading", { name: "Lease other-2" })).toBeTruthy();
    });
  });
});
