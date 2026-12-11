import { screen, waitFor } from "@testing-library/react";
import { shownToasts } from "@burrow/ui";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { HOME } from "../state/route";
import { useStore } from "../state/store";
import { openDocument } from "../test/documents";
import { withMenus } from "../test/popup";
import { renderWithQuery } from "../test/renderWithQuery";
import { AssignLineButton } from "./AssignLineButton";

const mocked = vi.mocked(api, true);

const toastMessages = () => shownToasts().map((t) => t.message);

const openMenu = async () => {
  renderWithQuery(withMenus(<AssignLineButton year={2026} lineId="line-9" title="Example Hosting" />));
  await userEvent.click(screen.getByRole("button", { name: "Assign Example Hosting" }));
};

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ route: HOME, back: [], forward: [], addPreview: null, menu: null });
  mocked.documentsOpen.mockResolvedValue([]);
  mocked.documentAddChoose.mockResolvedValue(null);
});

describe("AssignLineButton", () => {
  it("asks for the open documents of its year", async () => {
    renderWithQuery(<AssignLineButton year={2026} lineId="line-9" title="Example Hosting" />);

    await waitFor(() => expect(mocked.documentsOpen).toHaveBeenCalledWith(2026));
  });

  it("offers the actions for the line with the open documents between them", async () => {
    mocked.documentsOpen.mockResolvedValue([openDocument()]);
    renderWithQuery(withMenus(<AssignLineButton year={2026} lineId="line-9" title="Example Hosting" />));
    await screen.findByRole("button", { name: "Assign Example Hosting" });
    await waitFor(() => expect(mocked.documentsOpen).toHaveBeenCalled());
    await userEvent.click(screen.getByRole("button", { name: "Assign Example Hosting" }));

    const rows = (await screen.findAllByRole("menuitem")).map((row) => row.textContent);
    expect(rows).toEqual(["Attach PDF…", "Demo Cloud LtdDraft · €121.23", "Edit Bank Line…", "Show Bank Line"]);
    expect(screen.getByText("Give to an open document")).toBeTruthy();
  });

  it("starts the add flow on the bank line when Attach PDF… is chosen", async () => {
    await openMenu();

    await userEvent.click(await screen.findByRole("menuitem", { name: "Attach PDF…" }));

    await waitFor(() => expect(mocked.documentAddChoose).toHaveBeenCalledWith("line-9", null));
  });

  describe("open documents", () => {
    it("shows a disabled row when the year has none", async () => {
      await openMenu();

      const row = await screen.findByRole("menuitem", { name: "No open documents" });
      expect(row.getAttribute("aria-disabled")).toBe("true");
    });

    it("links the chosen document to the line and offers Undo", async () => {
      mocked.documentsOpen.mockResolvedValue([openDocument({ id: "doc-7", title: "Demo Cloud Ltd" })]);
      mocked.documentEdit.mockResolvedValue("Link Demo Cloud Ltd to Example Hosting");
      renderWithQuery(withMenus(<AssignLineButton year={2026} lineId="line-9" title="Example Hosting" />));
      await userEvent.click(await screen.findByRole("button", { name: "Assign Example Hosting" }));

      await userEvent.click(await screen.findByRole("menuitem", { name: /Demo Cloud Ltd/ }));

      await waitFor(() => expect(mocked.documentEdit).toHaveBeenCalledWith("doc-7", { field: "link", line: "line-9" }));
      await waitFor(() => expect(toastMessages()).toEqual(["Link Demo Cloud Ltd to Example Hosting"]));
      expect(shownToasts()[0].action?.label).toBe("Undo");
    });

    it("shows the error when the link is rejected", async () => {
      mocked.documentsOpen.mockResolvedValue([openDocument()]);
      mocked.documentEdit.mockRejectedValue({ kind: "conflict", message: "Document is locked", code: null });
      renderWithQuery(withMenus(<AssignLineButton year={2026} lineId="line-9" title="Example Hosting" />));
      await userEvent.click(await screen.findByRole("button", { name: "Assign Example Hosting" }));

      await userEvent.click(await screen.findByRole("menuitem", { name: /Demo Cloud Ltd/ }));

      await waitFor(() => expect(toastMessages()).toEqual(["Document is locked"]));
    });
  });

  describe("looking at the bank line", () => {
    it.each([
      ["Edit Bank Line…", true],
      ["Show Bank Line", false],
    ] as const)("opens the line's account at the line when %s is chosen", async (name, edit) => {
      mocked.lineAccount.mockResolvedValue("acc-3");
      await openMenu();

      await userEvent.click(await screen.findByRole("menuitem", { name }));

      await waitFor(() => expect(useStore.getState().route).toEqual({ page: "account", accountId: "acc-3", lineId: "line-9", edit }));
      expect(mocked.lineAccount).toHaveBeenCalledWith("line-9");
    });

    it("stays on the page and shows the error when the account cannot be found", async () => {
      mocked.lineAccount.mockRejectedValue({ kind: "not_found", message: "Line not found", code: null });
      await openMenu();

      await userEvent.click(await screen.findByRole("menuitem", { name: "Show Bank Line" }));

      await waitFor(() => expect(toastMessages()).toEqual(["Line not found"]));
      expect(useStore.getState().route).toEqual(HOME);
    });
  });
});
