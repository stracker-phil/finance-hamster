import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { openMenu } from "@burrow/ui";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { setLanguage } from "../i18n";
import { PdfCoversProbe } from "../test/PdfCoversProbe";
import { MenuHost } from "./MenuHost";
import { Modal } from "./Modal";

const mocked = vi.mocked(api, true);

function Harness({ label }: { label?: string }) {
  return (
    <>
      <button onClick={(e) => openMenu([{ text: "Archive" }, { text: "Export" }], e.currentTarget, label)}>Open</button>
      <MenuHost />
    </>
  );
}

const opener = () => screen.getByRole("button", { name: "Open" });

beforeEach(() => {
  vi.clearAllMocks();
  setLanguage("en");
});

describe("MenuHost", () => {
  it("names a menu opened without a label Menu", async () => {
    render(<Harness />);

    await userEvent.click(opener());

    expect(screen.getByRole("menu", { name: "Menu" })).toBeTruthy();
  });

  it("names a menu opened without a label Menü in German", async () => {
    setLanguage("de");
    render(<Harness />);

    await userEvent.click(opener());

    expect(screen.getByRole("menu", { name: "Menü" })).toBeTruthy();
  });

  it("keeps the label a menu was opened with", async () => {
    render(<Harness label="Actions" />);

    await userEvent.click(opener());

    expect(screen.getByRole("menu", { name: "Actions" })).toBeTruthy();
  });

  describe("PDF preview", () => {
    it("lets clicks through while the menu is open and is uncovered once it closes", async () => {
      render(
        <>
          <PdfCoversProbe />
          <Harness />
        </>,
      );
      expect(mocked.pdfViewCover).not.toHaveBeenCalled();

      await userEvent.click(opener());
      await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith(expect.objectContaining({ hidden: false, clickThrough: true })));

      await userEvent.keyboard("{Escape}");
      await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith({ hidden: false, holes: [], clickThrough: false }));
    });

    it("keeps the preview hidden under a sheet while its menu is open, lets clicks through, and Escape closes only the menu", async () => {
      render(
        <>
          <PdfCoversProbe />
          <Modal onClose={() => {}} labelledBy="title">
            <h2 id="title">Sheet</h2>
            <Harness />
          </Modal>
        </>,
      );
      await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith({ hidden: true, holes: [], clickThrough: false }));

      await userEvent.click(opener());
      await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith(expect.objectContaining({ hidden: true, clickThrough: true })));

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("menu")).toBeNull();
      expect(screen.getByRole("dialog", { name: "Sheet" })).toBeTruthy();
      await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith({ hidden: true, holes: [], clickThrough: false }));
    });
  });
});
