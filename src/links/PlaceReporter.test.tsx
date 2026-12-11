import { act, render } from "@testing-library/react";
import { shownToasts } from "@burrow/ui";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { useStore } from "../state/store";
import { PlaceReporter } from "./PlaceReporter";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ route: { page: "today" }, back: [], forward: [], filter: "", lineFilter: { open: false, conditions: [] } });
});

describe("PlaceReporter", () => {
  it("reports the page, the filter and the title when it appears", () => {
    useStore.setState({ route: { page: "year", year: 2026 }, filter: "  cloud " });

    render(<PlaceReporter title="Tax Year 2026" />);

    expect(mocked.linkHere).toHaveBeenLastCalledWith({ page: "year", year: 2026, attention: null, view: null }, "cloud", "Tax Year 2026");
  });

  it("reports again when the header filter changes", () => {
    render(<PlaceReporter title="Today" />);

    act(() => useStore.getState().setFilter("rent"));

    expect(mocked.linkHere).toHaveBeenLastCalledWith({ page: "today" }, "rent", "Today");
  });

  it("reports again when the route changes", () => {
    render(<PlaceReporter title="Today" />);

    act(() => useStore.getState().navigate({ page: "payslip", payslipId: "ps-1" }));

    expect(mocked.linkHere).toHaveBeenLastCalledWith({ page: "payslip", payslipId: "ps-1" }, "", "Today");
  });

  it("reports the line filter of the Account page", () => {
    useStore.setState({ route: { page: "account", accountId: "acc-1" } });
    render(<PlaceReporter title="Private" />);

    act(() => useStore.getState().setLineFilter({ open: true, conditions: [] }));

    expect(mocked.linkHere).toHaveBeenLastCalledWith(
      { page: "account", accountId: "acc-1", statementId: null, lineFilter: { open: true, conditions: [] } },
      "",
      "Private",
    );
  });

  it("reports again when the title changes", () => {
    useStore.setState({ route: { page: "statements" } });
    const { rerender } = render(<PlaceReporter title="Statements" />);

    rerender(<PlaceReporter title="Statements 2026" />);

    expect(mocked.linkHere).toHaveBeenLastCalledWith({ page: "statements", year: null }, "", "Statements 2026");
  });

  it("ignores a report Rust rejects", async () => {
    mocked.linkHere.mockRejectedValue({ kind: "io", message: "No window", code: null });

    render(<PlaceReporter title="Today" />);

    await vi.waitFor(() => expect(mocked.linkHere).toHaveBeenCalled());
    expect(shownToasts()).toEqual([]);
  });
});
