import { screen, within } from "@testing-library/react";
import { shownToasts } from "@burrow/ui";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api } from "../../api";
import { ConfirmHost } from "../../components/ConfirmSheet";
import { vendorView, vendorsView } from "../../test/documents";
import { choose, popUpOptions, popUpValue, withMenus } from "../../test/popup";
import { renderWithQuery } from "../../test/renderWithQuery";
import { VendorsPage } from "./VendorsPage";

const mocked = vi.mocked(api, true);
const ITEM_720 = "KZ 720 · Training";
const toasts = () => shownToasts().map((t) => [t.kind, t.message]);

const renderPage = () =>
  renderWithQuery(
    withMenus(
      <>
        <VendorsPage />
        <ConfirmHost />
      </>,
    ),
  );

const openSheet = async (name = "Demo Cloud Ltd") => {
  await screen.findByText(name);
  const index = screen.getAllByRole("button", { name: "Edit…" });
  const names = ["Demo Cloud Ltd", "Example Market"];
  await userEvent.click(index[names.indexOf(name)] ?? index[0]);
  return screen.getByRole("dialog", { name: "Edit Vendor" });
};

beforeEach(() => {
  vi.clearAllMocks();
  mocked.vendorsView.mockResolvedValue(vendorsView());
  mocked.vendorChange.mockResolvedValue("Changed vendor");
});

describe("VendorsPage", () => {
  describe("vendor list", () => {
    it("lists each vendor with its detail and an Edit… button", async () => {
      renderPage();

      expect(await screen.findByText("Demo Cloud Ltd")).toBeTruthy();
      expect(screen.getByText("2 documents · KZ 169")).toBeTruthy();
      expect(screen.getByText("Example Market")).toBeTruthy();
      expect(screen.getByText("1 document · KZ 720")).toBeTruthy();
      expect(screen.getAllByRole("button", { name: "Edit…" })).toHaveLength(2);
    });

    it("explains where vendors come from when there are none", async () => {
      mocked.vendorsView.mockResolvedValue(vendorsView({ vendors: [] }));
      renderPage();

      expect(await screen.findByText("No vendors yet")).toBeTruthy();
      expect(screen.queryByRole("button", { name: "Edit…" })).toBeNull();
    });
  });

  describe("search", () => {
    const search = async (query: string) => {
      await screen.findByText("Demo Cloud Ltd");
      await userEvent.type(screen.getByRole("searchbox", { name: "Search vendors" }), query);
    };

    it("narrows the vendors by name", async () => {
      renderPage();

      await search("market");

      expect(screen.getByText("Example Market")).toBeTruthy();
      expect(screen.queryByText("Demo Cloud Ltd")).toBeNull();
      expect(screen.getAllByRole("button", { name: "Edit…" })).toHaveLength(1);
    });

    it("narrows the vendors by detail", async () => {
      renderPage();

      await search("kz 720");

      expect(screen.getByText("Example Market")).toBeTruthy();
      expect(screen.queryByText("Demo Cloud Ltd")).toBeNull();
    });

    it("clears the query on Escape", async () => {
      renderPage();
      await search("market");

      await userEvent.keyboard("{Escape}");

      expect(screen.getByRole("searchbox", { name: "Search vendors" })).toHaveValue("");
      expect(screen.getAllByRole("button", { name: "Edit…" })).toHaveLength(2);
    });

    it("says so when no vendor matches", async () => {
      renderPage();

      await search("zzq");

      expect(screen.getByText("No vendor matches “zzq”")).toBeTruthy();
      expect(screen.queryByRole("button", { name: "Edit…" })).toBeNull();
      expect(screen.queryByText("No vendors yet")).toBeNull();
    });

    it("still explains where vendors come from when there are none at all", async () => {
      mocked.vendorsView.mockResolvedValue(vendorsView({ vendors: [] }));
      renderPage();

      await userEvent.type(await screen.findByRole("searchbox", { name: "Search vendors" }), "cloud");

      expect(screen.getByText("No vendors yet")).toBeTruthy();
      expect(screen.queryByText(/No vendor matches/)).toBeNull();
    });
  });

  describe("edit sheet", () => {
    it("is prefilled with the vendor's name and default item", async () => {
      mocked.vendorsView.mockResolvedValue(vendorsView({ vendors: [vendorView({ defaultItemKey: "kz-720" })] }));
      renderPage();

      await openSheet();

      expect(screen.getByLabelText<HTMLInputElement>("Name").value).toBe("Demo Cloud Ltd");
      expect(popUpValue("Default item")).toBe(ITEM_720);
    });

    it("shows the empty default item as the item of its last document", async () => {
      renderPage();

      await openSheet();

      expect(popUpValue("Default item")).toBe("The item of its last document");
    });

    it("saves a rename and a new default item in one change, and offers Undo", async () => {
      mocked.vendorChange.mockResolvedValue("Edit vendor");
      renderPage();
      await openSheet();

      await userEvent.clear(screen.getByLabelText("Name"));
      await userEvent.type(screen.getByLabelText("Name"), "Demo Cloud");
      await choose(userEvent, "Default item", ITEM_720);
      await userEvent.click(screen.getByRole("button", { name: "Save" }));

      await vi.waitFor(() => expect(screen.queryByRole("dialog", { name: "Edit Vendor" })).toBeNull());
      expect(mocked.vendorChange.mock.calls).toEqual([["ven-1", { kind: "save", name: "Demo Cloud", key: "kz-720" }]]);
      expect(shownToasts().at(-1)).toMatchObject({ kind: "success", message: "Edit vendor", action: { label: "Undo" } });
    });

    it("saves the empty default item as null", async () => {
      mocked.vendorsView.mockResolvedValue(vendorsView({ vendors: [vendorView({ defaultItemKey: "kz-720" })] }));
      renderPage();
      await openSheet();

      await choose(userEvent, "Default item", "The item of its last document");
      await userEvent.click(screen.getByRole("button", { name: "Save" }));

      await vi.waitFor(() => expect(mocked.vendorChange).toHaveBeenCalledWith("ven-1", { kind: "save", name: "Demo Cloud Ltd", key: null }));
    });

    it("closes without a toast when Rust reports nothing changed", async () => {
      mocked.vendorChange.mockResolvedValue(null);
      renderPage();
      await openSheet();

      await userEvent.click(screen.getByRole("button", { name: "Save" }));

      await vi.waitFor(() => expect(screen.queryByRole("dialog", { name: "Edit Vendor" })).toBeNull());
      expect(mocked.vendorChange.mock.calls).toEqual([["ven-1", { kind: "save", name: "Demo Cloud Ltd", key: null }]]);
      expect(toasts()).toEqual([]);
    });

    it("sends one change when Save is double-clicked", async () => {
      mocked.vendorChange.mockReturnValue(new Promise(() => {}));
      renderPage();
      await openSheet();

      await userEvent.dblClick(screen.getByRole("button", { name: "Save" }));

      expect(mocked.vendorChange.mock.calls).toEqual([["ven-1", { kind: "save", name: "Demo Cloud Ltd", key: null }]]);
    });

    it("closes on Cancel without saving", async () => {
      renderPage();
      await openSheet();
      await userEvent.type(screen.getByLabelText("Name"), " Group");

      await userEvent.click(screen.getByRole("button", { name: "Cancel" }));

      expect(mocked.vendorChange).not.toHaveBeenCalled();
      expect(screen.queryByRole("dialog", { name: "Edit Vendor" })).toBeNull();
    });

    it("shows the field message of a rejected change and stays open", async () => {
      mocked.vendorChange.mockRejectedValue({ kind: "invalid_input", message: "vendor.name: Name is already taken", code: null, field: { path: "vendor.name", message: "Name is already taken" } });
      renderPage();
      await openSheet();
      await userEvent.type(screen.getByLabelText("Name"), " Group");

      await userEvent.click(screen.getByRole("button", { name: "Save" }));

      expect((await screen.findByRole("alert")).textContent).toBe("Name is already taken");
      expect(screen.getByRole("dialog", { name: "Edit Vendor" })).toBeTruthy();
      expect(toasts()).toEqual([]);
    });

    it("shows the message of any other error", async () => {
      mocked.vendorChange.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      renderPage();
      await openSheet();
      await userEvent.type(screen.getByLabelText("Name"), " Group");

      await userEvent.click(screen.getByRole("button", { name: "Save" }));

      expect((await screen.findByRole("alert")).textContent).toBe("Disk full");
    });
  });

  describe("merge", () => {
    it("offers the other vendors, and enables Merge… once one is chosen", async () => {
      renderPage();
      await openSheet();

      expect(popUpValue("Merge into")).toBe("Choose a vendor");
      expect(await popUpOptions(userEvent, "Merge into")).toEqual(["Choose a vendor", "Example Market"]);
      expect(screen.getByRole("button", { name: "Merge…" })).toBeDisabled();

      await choose(userEvent, "Merge into", "Example Market");
      expect(popUpValue("Merge into")).toBe("Example Market");
      expect(screen.getByRole("button", { name: "Merge…" })).toBeEnabled();
    });

    it("merges into the chosen vendor after the confirmation", async () => {
      mocked.vendorChange.mockResolvedValue("Merged Demo Cloud Ltd into Example Market");
      renderPage();
      await openSheet();
      await choose(userEvent, "Merge into", "Example Market");

      await userEvent.click(screen.getByRole("button", { name: "Merge…" }));
      const confirm = await screen.findByRole("alertdialog", { name: "Merge Demo Cloud Ltd into Example Market?" });
      expect(mocked.vendorChange).not.toHaveBeenCalled();
      await userEvent.click(within(confirm).getByRole("button", { name: "Merge" }));

      await vi.waitFor(() => expect(mocked.vendorChange).toHaveBeenCalledWith("ven-1", { kind: "mergeInto", into: "ven-2" }));
      await vi.waitFor(() => expect(toasts()).toEqual([["success", "Merged Demo Cloud Ltd into Example Market"]]));
      expect(screen.queryByRole("dialog", { name: "Edit Vendor" })).toBeNull();
    });

    it("keeps the confirmation and the vendor sheet open with Rust's message when the merge is refused", async () => {
      mocked.vendorChange.mockRejectedValue({ kind: "invalid_input", message: "Tax year 2026 is closed", code: null });
      renderPage();
      await openSheet();
      await choose(userEvent, "Merge into", "Example Market");
      await userEvent.click(screen.getByRole("button", { name: "Merge…" }));

      await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Merge" }));

      expect(await within(screen.getByRole("alertdialog")).findByText("Tax year 2026 is closed")).toBeTruthy();
      expect(toasts()).toEqual([]);
      expect(screen.getByRole("dialog", { name: "Edit Vendor" })).toBeTruthy();
    });

    it("merges nothing when the confirmation is cancelled", async () => {
      renderPage();
      await openSheet();
      await choose(userEvent, "Merge into", "Example Market");
      await userEvent.click(screen.getByRole("button", { name: "Merge…" }));
      const confirm = await screen.findByRole("alertdialog");

      await userEvent.click(within(confirm).getByRole("button", { name: "Cancel" }));

      expect(mocked.vendorChange).not.toHaveBeenCalled();
    });

    it("offers no merge when it is the only vendor", async () => {
      mocked.vendorsView.mockResolvedValue(vendorsView({ vendors: [vendorView()] }));
      renderPage();
      await openSheet();

      expect(screen.queryByLabelText("Merge into")).toBeNull();
    });
  });

  describe("delete", () => {
    it("deletes a vendor no document uses", async () => {
      mocked.vendorsView.mockResolvedValue(vendorsView({ vendors: [vendorView({ unused: true, detail: "0 documents" })] }));
      mocked.vendorChange.mockResolvedValue("Deleted vendor Demo Cloud Ltd");
      renderPage();
      await openSheet();

      await userEvent.click(screen.getByRole("button", { name: "Delete" }));

      await vi.waitFor(() => expect(mocked.vendorChange).toHaveBeenCalledWith("ven-1", { kind: "delete" }));
      await vi.waitFor(() => expect(toasts()).toEqual([["success", "Deleted vendor Demo Cloud Ltd"]]));
    });

    it("offers no Delete while a document uses the vendor", async () => {
      renderPage();
      await openSheet();

      expect(screen.queryByRole("button", { name: "Delete" })).toBeNull();
    });
  });
});
