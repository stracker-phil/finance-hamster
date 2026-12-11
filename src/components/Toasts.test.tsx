import { render, screen, waitFor } from "@testing-library/react";
import { toast } from "@burrow/ui";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { setLanguage } from "../i18n";
import { PdfCoversProbe } from "../test/PdfCoversProbe";
import { Toasts } from "./Toasts";

const mocked = vi.mocked(api, true);

const BOX = { left: 300, top: 400, width: 200, height: 50, right: 500, bottom: 450, x: 300, y: 400, toJSON: () => ({}) };

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("Toasts", () => {
  it("shows an error toast with a title and its message", () => {
    toast("error", "Could not save");

    render(<Toasts />);

    const alert = screen.getByRole("alert");
    expect(alert.textContent).toContain("Something went wrong");
    expect(alert.textContent).toContain("Could not save");
  });

  it("writes the title, Details and Dismiss in German", () => {
    setLanguage("de");
    toast("error", "Konnte nicht speichern\nDisk full");

    render(<Toasts />);

    expect(screen.getByRole("alert").textContent).toContain("Etwas ist schiefgelaufen");
    expect(screen.getByRole("button", { name: "Details" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Schließen" })).toBeTruthy();
  });

  it("writes Hide details in German once the details are open", async () => {
    setLanguage("de");
    toast("error", "Konnte nicht speichern\nDisk full");
    render(<Toasts />);

    await userEvent.click(screen.getByRole("button", { name: "Details" }));

    expect(screen.getByRole("button", { name: "Details ausblenden" })).toBeTruthy();
  });

  it("cuts a hole for the toast in the PDF preview without hiding it, and sends the uncovered state once dismissed", async () => {
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(BOX);
    toast("error", "Could not save");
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
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(BOX);
    toast("error", "Could not save");
    toast("success", "Subscription deleted");
    render(
      <>
        <PdfCoversProbe />
        <Toasts />
      </>,
    );

    await waitFor(() => expect(mocked.pdfViewCover.mock.lastCall?.[0].holes).toHaveLength(2));
  });
});
