import { render } from "@testing-library/react";
import { shownToasts } from "@burrow/ui";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { useStore } from "./store";
import { useAppEvents } from "./useAppEvents";

const mocked = vi.mocked(api, true);

function Probe() {
  useAppEvents();
  return null;
}

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ route: { page: "today" }, back: [], forward: [], filter: "", lineFilter: { open: false, conditions: [] } });
});

describe("useAppEvents", () => {
  it("opens the place of a queued open event with its filter", async () => {
    mocked.takeLaunchEvents.mockResolvedValue([{ type: "open", place: { page: "documents", tab: "payslips" }, filter: "july" }]);

    render(<Probe />);

    await vi.waitFor(() => expect(useStore.getState().route).toMatchObject({ page: "documents", tab: "payslips" }));
    expect(useStore.getState().filter).toBe("july");
  });

  it("restores the line filter of an account place", async () => {
    const lineFilter = { open: true, conditions: [] };
    mocked.takeLaunchEvents.mockResolvedValue([{ type: "open", place: { page: "account", accountId: "acc-1", statementId: null, lineFilter }, filter: "" }]);

    render(<Probe />);

    await vi.waitFor(() => expect(useStore.getState().route).toMatchObject({ page: "account", accountId: "acc-1" }));
    expect(useStore.getState().lineFilter).toEqual(lineFilter);
  });

  it("shows an error event as an error toast", async () => {
    mocked.takeLaunchEvents.mockResolvedValue([{ type: "error", message: "Unknown link" }]);

    render(<Probe />);

    await vi.waitFor(() => expect(shownToasts().map((t) => t.message)).toEqual(["Unknown link"]));
    expect(useStore.getState().route).toEqual({ page: "today" });
  });
});
