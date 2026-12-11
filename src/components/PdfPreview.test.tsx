import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { PdfPreview } from "./PdfPreview";

const mocked = vi.mocked(api, true);

let rect = { left: 10, top: 20, width: 300, height: 400 };
let border = 0;

const CLIENT_BOX: Record<string, () => number> = {
  clientLeft: () => border,
  clientTop: () => border,
  clientWidth: () => rect.width - 2 * border,
  clientHeight: () => rect.height - 2 * border,
};

beforeEach(() => {
  vi.clearAllMocks();
  mocked.pdfViewPrepare.mockReset().mockResolvedValue(1);
  for (const fn of [mocked.pdfViewShow, mocked.pdfViewMove, mocked.pdfViewHide]) fn.mockReset().mockResolvedValue(undefined);
  rect = { left: 10, top: 20, width: 300, height: 400 };
  border = 0;
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(() => rect as DOMRect);
  for (const [name, get] of Object.entries(CLIENT_BOX)) Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get });
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) => {
    callback(0);
    return 1;
  });
});

afterEach(() => {
  vi.restoreAllMocks();
  for (const name of Object.keys(CLIENT_BOX)) Reflect.deleteProperty(HTMLElement.prototype, name);
});

function deferred<T = void>() {
  let resolve!: (value: T) => void;
  let reject!: () => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = () => rej(new Error("No such PDF"));
  });
  return { promise, resolve, reject };
}

const flush = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

describe("PdfPreview", () => {
  it("prepares the PDF of its source on mount", async () => {
    render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);

    await waitFor(() => expect(mocked.pdfViewPrepare).toHaveBeenCalledWith({ kind: "statement", id: "s1" }));
  });

  it("shows the prepared token in the frame of its box", async () => {
    mocked.pdfViewPrepare.mockResolvedValue(5);

    render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);

    await waitFor(() => expect(mocked.pdfViewShow).toHaveBeenCalledWith(5, { x: 10, y: 20, width: 300, height: 400 }));
  });

  it("shows the PDF in the box inside the border, so the rounded border stays visible", async () => {
    border = 2;

    render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);

    await waitFor(() => expect(mocked.pdfViewShow).toHaveBeenCalledWith(1, { x: 12, y: 22, width: 296, height: 396 }));
  });

  it("moves the view to the box inside the border", async () => {
    border = 2;
    render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);

    await waitFor(() => expect(mocked.pdfViewMove).toHaveBeenCalledWith({ x: 12, y: 22, width: 296, height: 396 }));
  });

  it("hides the native view on unmount", () => {
    const { unmount } = render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);
    expect(mocked.pdfViewHide).not.toHaveBeenCalled();

    unmount();

    expect(mocked.pdfViewHide).toHaveBeenCalled();
  });

  it("hides the old PDF before it shows the new one when the source changes", async () => {
    mocked.pdfViewPrepare.mockResolvedValueOnce(1).mockResolvedValueOnce(2);
    const { rerender } = render(<PdfPreview source={{ kind: "document", id: "d1" }} />);
    await waitFor(() => expect(mocked.pdfViewShow).toHaveBeenCalledWith(1, expect.anything()));

    rerender(<PdfPreview source={{ kind: "document", id: "d2" }} />);

    await waitFor(() => expect(mocked.pdfViewShow).toHaveBeenLastCalledWith(2, expect.anything()));
    expect(mocked.pdfViewPrepare).toHaveBeenLastCalledWith({ kind: "document", id: "d2" });
    expect(mocked.pdfViewHide.mock.invocationCallOrder[0]).toBeLessThan(mocked.pdfViewShow.mock.invocationCallOrder[1]);
  });

  it("shows no message while the PDF can be shown", async () => {
    render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);

    await waitFor(() => expect(mocked.pdfViewMove).toHaveBeenCalled());
    expect(screen.queryByText("This PDF can't be shown.")).toBeNull();
  });

  it("shows a message when the PDF cannot be prepared, and never shows the view", async () => {
    mocked.pdfViewPrepare.mockRejectedValue({ kind: "not_found", message: "No such PDF", code: null });

    render(<PdfPreview source={{ kind: "statement", id: "gone" }} />);

    expect(await screen.findByText("This PDF can't be shown.")).toBeTruthy();
    expect(mocked.pdfViewShow).not.toHaveBeenCalled();
  });

  it("shows a message when the prepared PDF cannot be shown", async () => {
    mocked.pdfViewShow.mockRejectedValue({ kind: "not_found", message: "No such PDF", code: null });

    render(<PdfPreview source={{ kind: "statement", id: "gone" }} />);

    expect(await screen.findByText("This PDF can't be shown.")).toBeTruthy();
  });

  it("clears the message when another source shows", async () => {
    mocked.pdfViewPrepare.mockRejectedValueOnce({ kind: "not_found", message: "No such PDF", code: null });
    const { rerender } = render(<PdfPreview source={{ kind: "statement", id: "gone" }} />);
    await screen.findByText("This PDF can't be shown.");

    rerender(<PdfPreview source={{ kind: "statement", id: "s2" }} />);

    await waitFor(() => expect(screen.queryByText("This PDF can't be shown.")).toBeNull());
  });

  describe("when the source goes away before the PDF is prepared", () => {
    it("never shows the stale token after unmount, and hides the view", async () => {
      const prepared = deferred<number>();
      mocked.pdfViewPrepare.mockReturnValue(prepared.promise);
      const { unmount } = render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);

      unmount();
      prepared.resolve(7);
      await flush();

      expect(mocked.pdfViewShow).not.toHaveBeenCalled();
      expect(mocked.pdfViewHide).toHaveBeenCalled();
    });

    it("never shows the stale token after the source changed, only the new one", async () => {
      const first = deferred<number>();
      mocked.pdfViewPrepare.mockReturnValueOnce(first.promise).mockResolvedValueOnce(2);
      const { rerender } = render(<PdfPreview source={{ kind: "document", id: "d1" }} />);

      rerender(<PdfPreview source={{ kind: "document", id: "d2" }} />);
      await waitFor(() => expect(mocked.pdfViewShow).toHaveBeenCalledWith(2, expect.anything()));
      first.resolve(1);
      await flush();

      expect(mocked.pdfViewShow).toHaveBeenCalledTimes(1);
      expect(mocked.pdfViewShow).not.toHaveBeenCalledWith(1, expect.anything());
      expect(mocked.pdfViewHide).toHaveBeenCalled();
    });

    it("shows no message when a rejected prepare comes after unmount", async () => {
      const prepared = deferred<number>();
      mocked.pdfViewPrepare.mockReturnValue(prepared.promise);
      const { unmount } = render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);
      unmount();

      prepared.reject();
      await flush();

      expect(screen.queryByText("This PDF can't be shown.")).toBeNull();
    });
  });

  describe("moving along", () => {
    it("sends the new frame when the window is resized after the PDF is shown", async () => {
      render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);
      await waitFor(() => expect(mocked.pdfViewMove).toHaveBeenCalled());
      mocked.pdfViewMove.mockClear();
      rect = { left: 10, top: 20, width: 500, height: 600 };

      fireEvent(window, new Event("resize"));

      expect(mocked.pdfViewMove).toHaveBeenCalledWith({ x: 10, y: 20, width: 500, height: 600 });
    });

    it("sends the new frame when something scrolls", async () => {
      render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);
      await waitFor(() => expect(mocked.pdfViewMove).toHaveBeenCalled());
      mocked.pdfViewMove.mockClear();
      rect = { left: 10, top: -80, width: 300, height: 400 };

      fireEvent.scroll(document.body);

      expect(mocked.pdfViewMove).toHaveBeenCalledWith({ x: 10, y: -80, width: 300, height: 400 });
    });

    it("sends no move before the PDF is shown", async () => {
      const shown = deferred();
      mocked.pdfViewShow.mockReturnValue(shown.promise);
      render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);
      await waitFor(() => expect(mocked.pdfViewShow).toHaveBeenCalled());

      fireEvent(window, new Event("resize"));
      expect(mocked.pdfViewMove).not.toHaveBeenCalled();

      shown.resolve();
      await waitFor(() => expect(mocked.pdfViewMove).toHaveBeenCalled());
    });

    it("sends no move before the PDF is prepared", async () => {
      const prepared = deferred<number>();
      mocked.pdfViewPrepare.mockReturnValue(prepared.promise);
      render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);

      fireEvent(window, new Event("resize"));
      expect(mocked.pdfViewMove).not.toHaveBeenCalled();

      prepared.resolve(1);
      await waitFor(() => expect(mocked.pdfViewMove).toHaveBeenCalled());
    });

    it("sends no move after unmount", async () => {
      const { unmount } = render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);
      await waitFor(() => expect(mocked.pdfViewMove).toHaveBeenCalled());
      mocked.pdfViewMove.mockClear();
      unmount();

      fireEvent(window, new Event("resize"));

      expect(mocked.pdfViewMove).not.toHaveBeenCalled();
    });

    it("sends no move when the show resolves after unmount", async () => {
      const shown = deferred();
      mocked.pdfViewShow.mockReturnValue(shown.promise);
      const { unmount } = render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);
      await waitFor(() => expect(mocked.pdfViewShow).toHaveBeenCalled());
      unmount();

      shown.resolve();
      await flush();

      expect(mocked.pdfViewMove).not.toHaveBeenCalled();
    });

    it("sends no move for the old PDF when its show resolves after the source changed", async () => {
      const first = deferred();
      mocked.pdfViewPrepare.mockResolvedValueOnce(1).mockResolvedValueOnce(2);
      mocked.pdfViewShow.mockReturnValueOnce(first.promise);
      const { rerender } = render(<PdfPreview source={{ kind: "document", id: "d1" }} />);
      await waitFor(() => expect(mocked.pdfViewShow).toHaveBeenCalledWith(1, expect.anything()));
      rerender(<PdfPreview source={{ kind: "document", id: "d2" }} />);
      await waitFor(() => expect(mocked.pdfViewMove).toHaveBeenCalled());
      mocked.pdfViewMove.mockClear();

      first.resolve();
      await flush();

      expect(mocked.pdfViewMove).not.toHaveBeenCalled();
    });

    it("shows no message when a rejected show comes after unmount", async () => {
      const shown = deferred();
      mocked.pdfViewShow.mockReturnValue(shown.promise);
      const { unmount } = render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);
      await waitFor(() => expect(mocked.pdfViewShow).toHaveBeenCalled());
      unmount();

      shown.reject();
      await flush();

      expect(screen.queryByText("This PDF can't be shown.")).toBeNull();
    });

    it("ignores a rejected move", async () => {
      mocked.pdfViewMove.mockRejectedValue({ kind: "internal", message: "No view", code: null });
      render(<PdfPreview source={{ kind: "statement", id: "s1" }} />);
      await waitFor(() => expect(mocked.pdfViewMove).toHaveBeenCalled());

      fireEvent(window, new Event("resize"));

      expect(screen.queryByText("This PDF can't be shown.")).toBeNull();
    });
  });
});
