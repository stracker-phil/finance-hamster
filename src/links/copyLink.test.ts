import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { runPageCommand } from "../commands/pageCommands";
import { useStore } from "../state/store";

const mocked = vi.mocked(api, true);
const toasts = () => useStore.getState().toasts.map((t) => ({ kind: t.kind, message: t.message }));

beforeEach(() => {
  vi.clearAllMocks();
  mocked.linkCurrent.mockResolvedValue(null);
  useStore.setState({ toasts: [] });
});

describe("the edit:copy-link command", () => {
  it("copies the link to the page shown and says so", async () => {
    mocked.linkCurrent.mockResolvedValue({ url: "hamster://open?page=today", title: "Today", markdown: "[Today](hamster://open?page=today)" });

    runPageCommand("edit:copy-link");

    await vi.waitFor(() => expect(toasts()).toEqual([{ kind: "success", message: "Copied the link to Today" }]));
    expect(navigator.clipboard.writeText).toHaveBeenCalledWith("hamster://open?page=today");
  });

  it("does nothing when there is no page to link to", async () => {
    runPageCommand("edit:copy-link");

    await vi.waitFor(() => expect(mocked.linkCurrent).toHaveBeenCalled());
    await Promise.resolve();
    expect(navigator.clipboard.writeText).not.toHaveBeenCalled();
    expect(toasts()).toEqual([]);
  });

  it("reports a failure to read the link as an error toast", async () => {
    mocked.linkCurrent.mockRejectedValue({ kind: "io", message: "No window", code: null });

    runPageCommand("edit:copy-link");

    await vi.waitFor(() => expect(toasts()).toEqual([{ kind: "error", message: "No window" }]));
    expect(navigator.clipboard.writeText).not.toHaveBeenCalled();
  });

  it("reports a clipboard failure as an error toast", async () => {
    mocked.linkCurrent.mockResolvedValue({ url: "hamster://open?page=today", title: "Today", markdown: "" });
    vi.mocked(navigator.clipboard.writeText).mockRejectedValueOnce(new Error("Clipboard denied"));

    runPageCommand("edit:copy-link");

    await vi.waitFor(() => expect(toasts()).toEqual([{ kind: "error", message: "Clipboard denied" }]));
  });
});
