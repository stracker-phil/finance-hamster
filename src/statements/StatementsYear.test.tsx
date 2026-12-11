import { installPageKeys } from "@burrow/ui";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { HOME } from "../state/route";
import { useStore } from "../state/store";
import { renderWithQuery } from "../test/renderWithQuery";
import { coverage } from "../test/statements";
import { StatementsYear } from "./StatementsYear";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ route: HOME, back: [], forward: [], filter: "", statementsYear: null });
  mocked.statementsCoverage.mockResolvedValue(coverage());
  return installPageKeys();
});

describe("StatementsYear", () => {
  it("shows the year it covers between its arrows", async () => {
    renderWithQuery(<StatementsYear />);

    expect(await screen.findByText("2026")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Next Year" })).toBeDisabled();
  });

  it("navigates to the previous year and remembers it when its arrow is clicked", async () => {
    renderWithQuery(<StatementsYear />);

    await userEvent.click(await screen.findByRole("button", { name: "Previous Year" }));

    expect(useStore.getState().route).toEqual({ page: "statements", year: 2025 });
    expect(useStore.getState().statementsYear).toBe(2025);
  });

  it("keeps the filter and adds no Back step when a year is stepped to", async () => {
    useStore.getState().navigate({ page: "statements" });
    useStore.getState().setFilter("rent");
    renderWithQuery(<StatementsYear />);

    await userEvent.click(await screen.findByRole("button", { name: "Previous Year" }));

    expect(useStore.getState().filter).toBe("rent");
    expect(useStore.getState().back.map((v) => v.route)).toEqual([HOME]);
  });

  it("steps to the previous year on the left arrow key like its button does", async () => {
    renderWithQuery(<StatementsYear />);
    await screen.findByText("2026");

    await userEvent.keyboard("{ArrowLeft}");

    expect(useStore.getState().route).toEqual({ page: "statements", year: 2025 });
    expect(useStore.getState().statementsYear).toBe(2025);
  });
});
