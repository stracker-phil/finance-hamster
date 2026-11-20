import { act, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { useStore } from "../state/store";
import { renderWithQuery } from "../test/renderWithQuery";
import { categoryChoice } from "../test/year";
import { YearSheetHost } from "./YearSheetHost";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ yearSheet: null, toasts: [] });
  mocked.yearCloseCheck.mockResolvedValue({ blockers: [], warnings: [] });
  mocked.yearCategories.mockResolvedValue([categoryChoice()]);
});

describe("YearSheetHost", () => {
  it("renders nothing while no sheet is chosen", () => {
    renderWithQuery(<YearSheetHost />);

    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("shows the Close Year sheet of the chosen year", async () => {
    useStore.setState({ yearSheet: { kind: "close", year: 2025 } });
    renderWithQuery(<YearSheetHost />);

    expect(await screen.findByRole("dialog", { name: "Close Tax Year 2025?" })).toBeTruthy();
  });

  it("shows the Categories sheet of the chosen year", async () => {
    useStore.setState({ yearSheet: { kind: "categories", year: 2025 } });
    renderWithQuery(<YearSheetHost />);

    expect(await screen.findByRole("dialog", { name: "Categories for 2025" })).toBeTruthy();
  });

  it("shows the Export sheet of the chosen year", async () => {
    useStore.setState({ yearSheet: { kind: "export", year: 2025 } });
    renderWithQuery(<YearSheetHost />);

    expect(await screen.findByRole("dialog", { name: "Export Tax Year 2025" })).toBeTruthy();
  });

  it("clears the choice and removes the sheet when it is closed", async () => {
    useStore.setState({ yearSheet: { kind: "categories", year: 2025 } });
    renderWithQuery(<YearSheetHost />);

    await userEvent.click(await screen.findByRole("button", { name: "Done" }));

    expect(useStore.getState().yearSheet).toBeNull();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("shows a sheet that is chosen after it was first rendered", async () => {
    renderWithQuery(<YearSheetHost />);

    act(() => useStore.getState().setYearSheet({ kind: "close", year: 2026 }));

    expect(await screen.findByRole("dialog", { name: "Close Tax Year 2026?" })).toBeTruthy();
  });
});
