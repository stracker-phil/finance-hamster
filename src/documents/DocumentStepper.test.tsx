import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type Neighbours, type PdfSource, type Target } from "../api";
import { HOME, type Route } from "../state/route";
import { useStore } from "../state/store";
import { renderWithQuery as render } from "../test/renderWithQuery";
import { DocumentStepper } from "./DocumentStepper";

const mocked = vi.mocked(api, true);

const payslip: Target = { page: "payslip", payslipId: "ps-2", year: 2025 };
const invoice: Target = { page: "document", documentId: "doc-2", year: 2026 };
const statement: Target = { page: "statement", statementId: "st-2" };
const other: Target = { page: "other", otherId: "other-2" };

const neighbours = (patch: Partial<Neighbours> = {}): Neighbours => ({ previous: null, next: null, position: "3 of 12", ...patch });

const current: Route = { page: "document", documentId: "doc-1", year: 2026 };

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ route: current, back: [{ route: HOME, filter: "", scroll: 0 }], forward: [] });
  mocked.pdfNeighbours.mockResolvedValue(neighbours());
});

const previous = () => screen.getByRole<HTMLButtonElement>("button", { name: "Previous Document" });
const next = () => screen.getByRole<HTMLButtonElement>("button", { name: "Next Document" });

function show(source: PdfSource = { kind: "document", id: "doc-1" }, year: number | null = 2026) {
  render(<DocumentStepper source={source} year={year} />);
}

describe("DocumentStepper", () => {
  it("shows the position once it is known", async () => {
    show();

    expect(await screen.findByText("3 of 12")).toBeTruthy();
    expect(screen.getByRole("group", { name: "Documents" })).toBeTruthy();
  });

  it("asks for the neighbours of its source in its year", async () => {
    show({ kind: "payslip", id: "ps-1" }, null);

    await screen.findByRole("group", { name: "Documents" });
    await waitFor(() => expect(mocked.pdfNeighbours).toHaveBeenCalledWith({ kind: "payslip", id: "ps-1" }, null));
  });

  it("shows both arrows disabled while the neighbours are loading", () => {
    mocked.pdfNeighbours.mockReturnValue(new Promise(() => {}));

    show();

    expect(previous().disabled).toBe(true);
    expect(next().disabled).toBe(true);
  });

  it.each<[string, PdfSource, number | null, Target, Route]>([
    ["a payslip, with its year", { kind: "payslip", id: "ps-1" }, null, payslip, { page: "payslip", payslipId: "ps-2", year: 2025 }],
    ["a document, keeping the year", { kind: "document", id: "doc-1" }, 2026, invoice, { page: "document", documentId: "doc-2", year: 2026 }],
    ["a statement", { kind: "statement", id: "st-1" }, null, statement, { page: "statement", statementId: "st-2" }],
    ["an other document", { kind: "other", id: "other-1" }, null, other, { page: "other", otherId: "other-2" }],
  ])("replaces the route with the next neighbour's page for %s", async (_name, source, year, target, route) => {
    mocked.pdfNeighbours.mockResolvedValue(neighbours({ next: target }));
    show(source, year);
    await waitFor(() => expect(next().disabled).toBe(false));

    await userEvent.click(next());

    expect(useStore.getState().route).toEqual(route);
  });

  it("replaces the route with the previous neighbour's page when its arrow is clicked", async () => {
    mocked.pdfNeighbours.mockResolvedValue(neighbours({ previous: invoice }));
    show();
    await waitFor(() => expect(previous().disabled).toBe(false));

    await userEvent.click(previous());

    expect(useStore.getState().route).toEqual({ page: "document", documentId: "doc-2", year: 2026 });
  });

  it("keeps the history unchanged so leaving still returns to the list", async () => {
    mocked.pdfNeighbours.mockResolvedValue(neighbours({ next: statement }));
    show();
    await waitFor(() => expect(next().disabled).toBe(false));
    const back = useStore.getState().back;

    await userEvent.click(next());

    expect(useStore.getState().back).toEqual(back);
    expect(useStore.getState().forward).toEqual([]);
  });

  it("steps to the next neighbour on → and the previous on ←", async () => {
    mocked.pdfNeighbours.mockResolvedValue(neighbours({ previous: payslip, next: other }));
    show();
    await waitFor(() => expect(next().disabled).toBe(false));

    await userEvent.keyboard("{ArrowRight}");
    expect(useStore.getState().route).toEqual({ page: "other", otherId: "other-2" });

    await userEvent.keyboard("{ArrowLeft}");
    expect(useStore.getState().route).toEqual({ page: "payslip", payslipId: "ps-2", year: 2025 });
  });

  it("disables the previous arrow at the first document and leaves ← alone", async () => {
    mocked.pdfNeighbours.mockResolvedValue(neighbours({ next: other }));
    show();
    await waitFor(() => expect(next().disabled).toBe(false));

    await userEvent.keyboard("{ArrowLeft}");

    expect(previous().disabled).toBe(true);
    expect(useStore.getState().route).toEqual(current);
  });

  it("disables the next arrow at the last document and leaves → alone", async () => {
    mocked.pdfNeighbours.mockResolvedValue(neighbours({ previous: other }));
    show();
    await waitFor(() => expect(previous().disabled).toBe(false));

    await userEvent.keyboard("{ArrowRight}");

    expect(next().disabled).toBe(true);
    expect(useStore.getState().route).toEqual(current);
  });
});
