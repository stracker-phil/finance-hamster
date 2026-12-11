import { render } from "@testing-library/react";
import { shownToasts } from "@burrow/ui";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type LaunchEvent } from "../api";
import { events } from "../test/apiMock";
import { useStore } from "./store";
import { useAppEvents } from "./useAppEvents";

const mocked = vi.mocked(api, true);

/** Rust delivers what it held once the page says it listens. */
function holdForPage(...held: LaunchEvent[]) {
  mocked.launchListen.mockImplementation(async () => {
    for (const event of held) events.emit("launch", event);
  });
}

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
    holdForPage({ type: "open", place: { page: "documents", tab: "payslips" }, filter: "july" });

    render(<Probe />);

    await vi.waitFor(() => expect(useStore.getState().route).toMatchObject({ page: "documents", tab: "payslips" }));
    expect(useStore.getState().filter).toBe("july");
  });

  it("restores the line filter of an account place", async () => {
    const lineFilter = { open: true, conditions: [] };
    holdForPage({ type: "open", place: { page: "account", accountId: "acc-1", statementId: null, lineFilter }, filter: "" });

    render(<Probe />);

    await vi.waitFor(() => expect(useStore.getState().route).toMatchObject({ page: "account", accountId: "acc-1" }));
    expect(useStore.getState().lineFilter).toEqual(lineFilter);
  });

  it("shows an error event as an error toast", async () => {
    holdForPage({ type: "error", message: "Unknown link" });

    render(<Probe />);

    await vi.waitFor(() => expect(shownToasts().map((t) => t.message)).toEqual(["Unknown link"]));
    expect(useStore.getState().route).toEqual({ page: "today" });
  });

  it("ends on the place of the last of two held open events", async () => {
    holdForPage(
      { type: "open", place: { page: "documents", tab: "payslips" }, filter: "" },
      { type: "open", place: { page: "subscriptions", subscriptionId: null }, filter: "" },
    );

    render(<Probe />);

    await vi.waitFor(() => expect(useStore.getState().route).toMatchObject({ page: "subscriptions" }));
    expect(useStore.getState().back.at(-1)?.route).toMatchObject({ page: "documents", tab: "payslips" });
  });

  it("shows the error and opens the place of an error event held before an open event", async () => {
    holdForPage({ type: "error", message: "Unknown link" }, { type: "open", place: { page: "subscriptions", subscriptionId: null }, filter: "" });

    render(<Probe />);

    await vi.waitFor(() => expect(useStore.getState().route).toMatchObject({ page: "subscriptions" }));
    expect(shownToasts().map((t) => t.message)).toContain("Unknown link");
  });

  it("handles an event emitted live before Rust delivers the held ones exactly once", async () => {
    mocked.launchListen.mockImplementation(async () => {
      events.emit("launch", { type: "error", message: "Live link failed" });
      events.emit("launch", { type: "open", place: { page: "subscriptions", subscriptionId: null }, filter: "" });
    });

    render(<Probe />);

    await vi.waitFor(() => expect(useStore.getState().route).toMatchObject({ page: "subscriptions" }));
    expect(shownToasts().filter((t) => t.message === "Live link failed")).toHaveLength(1);
  });
});
