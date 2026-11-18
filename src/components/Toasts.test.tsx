import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { useStore } from "../state/store";
import { PdfCoversProbe } from "../test/PdfCoversProbe";
import { Toasts } from "./Toasts";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ toasts: [], pdfCovers: [] });
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("Toasts", () => {
  it("shows an error toast with a title and its message", () => {
    useStore.getState().showToast("error", "Could not save");

    render(<Toasts />);

    const alert = screen.getByRole("alert");
    expect(alert.textContent).toContain("Something went wrong");
    expect(alert.textContent).toContain("Could not save");
  });

  it("stops announcing a toast when it is dismissed with the pointer over it", async () => {
    useStore.getState().showToast("error", "Could not save");
    render(<Toasts />);

    await userEvent.click(screen.getByRole("button", { name: "Dismiss" }));

    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("removes a toast at once when it is dismissed while the pointer is elsewhere", () => {
    useStore.getState().showToast("error", "Could not save");
    render(<Toasts />);

    act(() => useStore.getState().dismissToast(useStore.getState().toasts[0].id));

    expect(screen.queryByText("Could not save")).toBeNull();
  });

  it("lists toasts in the order they came, so the column that grows upward shows the newest on top", () => {
    useStore.getState().showToast("success", "First saved");
    useStore.getState().showToast("info", "Second saved");

    render(<Toasts />);

    expect(screen.getAllByRole("status").map((toast) => toast.textContent)).toEqual(["First saved", "Second saved"]);
  });

  describe("while the pointer is over the stack", () => {
    const showTwo = () => {
      useStore.getState().showToast("success", "Subscription deleted", { label: "Undo", run });
      useStore.getState().showToast("info", "Backup finished");
    };
    const run = vi.fn();
    const statuses = () => screen.getAllByRole("status").map((toast) => toast.textContent);

    it("runs Undo and leaves an invisible slot for the toast, which no longer announces itself", async () => {
      showTwo();
      render(<Toasts />);

      await userEvent.click(screen.getByRole("button", { name: "Undo" }));

      expect(run).toHaveBeenCalled();
      const slot = screen.getByText("Subscription deleted").closest(".toast");
      expect(slot?.classList.contains("toast--gone")).toBe(true);
      expect(slot?.getAttribute("aria-hidden")).toBe("true");
      expect(slot?.getAttribute("role")).toBeNull();
      expect(statuses()).toEqual(["Backup finished"]);
    });

    it("leaves the other toasts where they are", async () => {
      showTwo();
      render(<Toasts />);

      await userEvent.click(screen.getByRole("button", { name: "Undo" }));

      const order = Array.from(document.querySelectorAll(".toast")).map((toast) => toast.textContent);
      expect(order).toEqual(expect.arrayContaining(["Backup finished"]));
      expect(order.findIndex((text) => text?.includes("Subscription deleted"))).toBeLessThan(order.findIndex((text) => text === "Backup finished"));
    });

    it("adds a new toast after the kept slots", async () => {
      showTwo();
      render(<Toasts />);
      await userEvent.click(screen.getByRole("button", { name: "Undo" }));

      act(() => useStore.getState().showToast("info", "Export finished"));

      expect(statuses()).toEqual(["Backup finished", "Export finished"]);
      expect(screen.getByText("Subscription deleted").closest(".toast")?.classList.contains("toast--gone")).toBe(true);
    });

    it("removes the dismissed slots once the pointer leaves", async () => {
      showTwo();
      const { container } = render(<Toasts />);
      await userEvent.click(screen.getByRole("button", { name: "Undo" }));

      await userEvent.unhover(container.firstElementChild as HTMLElement);

      expect(screen.queryByText("Subscription deleted")).toBeNull();
      expect(statuses()).toEqual(["Backup finished"]);
    });

    it("keeps a dismissed slot however long the pointer stays", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      try {
        showTwo();
        render(<Toasts />);
        await userEvent.click(screen.getByRole("button", { name: "Undo" }));

        await vi.advanceTimersByTimeAsync(60_000);

        expect(screen.getByText("Subscription deleted").closest(".toast")?.classList.contains("toast--gone")).toBe(true);
      } finally {
        vi.useRealTimers();
      }
    });
  });

  describe("an error with more lines than a headline", () => {
    const showLong = () => {
      useStore.getState().showToast("error", "Could not save\nDisk full\nraw trace");
      render(<Toasts />);
    };

    it("keeps the headline and offers Details", () => {
      showLong();

      expect(screen.getByText("Could not save")).toBeTruthy();
      expect(screen.queryByText(/raw trace/)).toBeNull();
      expect(screen.getByRole("button", { name: "Details" }).getAttribute("aria-expanded")).toBe("false");
    });

    it("renames the toggle Hide details when opened, and shows the details above the message", async () => {
      showLong();

      await userEvent.click(screen.getByRole("button", { name: "Details" }));

      expect(screen.getByRole("button", { name: "Hide details" }).getAttribute("aria-expanded")).toBe("true");
      const details = screen.getByText(/raw trace/);
      expect(details.textContent).toBe("Disk full\nraw trace");
      expect(details.compareDocumentPosition(screen.getByText("Could not save")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });

    it("hides the details again and names the toggle Details", async () => {
      showLong();
      await userEvent.click(screen.getByRole("button", { name: "Details" }));

      await userEvent.click(screen.getByRole("button", { name: "Hide details" }));

      expect(screen.queryByText(/raw trace/)).toBeNull();
      expect(screen.getByRole("button", { name: "Details" }).getAttribute("aria-expanded")).toBe("false");
    });
  });

  it("shows a repeated error once with its count", () => {
    useStore.getState().showToast("error", "Disk full");
    useStore.getState().showToast("error", "Disk full");

    render(<Toasts />);

    expect(screen.getAllByRole("alert")).toHaveLength(1);
    expect(screen.getByText("Something went wrong (×2)")).toBeTruthy();
  });

  it("cuts a hole for the toast in the PDF preview without hiding it, and sends the uncovered state once dismissed", async () => {
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({ left: 300, top: 400, width: 200, height: 50, right: 500, bottom: 450, x: 300, y: 400, toJSON: () => ({}) });
    useStore.getState().showToast("error", "Could not save");
    render(
      <>
        <PdfCoversProbe />
        <Toasts />
      </>,
    );
    await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith({ hidden: false, holes: [{ frame: { x: 299, y: 399, width: 202, height: 52 }, radius: 1 }], clickThrough: false }));

    await userEvent.click(screen.getByRole("button", { name: "Dismiss" }));

    await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith({ hidden: false, holes: [], clickThrough: false }));
  });

  it("cuts one hole per toast rather than one for the whole stack", async () => {
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({ left: 300, top: 400, width: 200, height: 50, right: 500, bottom: 450, x: 300, y: 400, toJSON: () => ({}) });
    useStore.getState().showToast("error", "Could not save");
    useStore.getState().showToast("success", "Subscription deleted");
    render(
      <>
        <PdfCoversProbe />
        <Toasts />
      </>,
    );

    await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith(expect.objectContaining({ holes: expect.arrayContaining([expect.anything()]) })));
    const sent = mocked.pdfViewCover.mock.lastCall?.[0];
    expect(sent?.holes).toHaveLength(2);
  });

  it("shows a toast action by its label and runs it on click", async () => {
    const run = vi.fn();
    useStore.getState().showToast("success", "Subscription deleted", { label: "Undo", run });
    render(<Toasts />);

    await userEvent.click(screen.getByRole("button", { name: "Undo" }));

    expect(run).toHaveBeenCalled();
    expect(screen.queryByRole("status")).toBeNull();
  });
});
