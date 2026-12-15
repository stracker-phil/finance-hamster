import { screen, within } from "@testing-library/react";
import { shownToasts } from "@burrow/ui";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api } from "../../api";
import { ConfirmHost } from "../../components/ConfirmSheet";
import { ruleForm, ruleView, rulesView } from "../../test/lineRules";
import { renderWithQuery } from "../../test/renderWithQuery";
import { RulesPage } from "./RulesPage";

const mocked = vi.mocked(api, true);
const messages = () => shownToasts().map((t) => t.message);

const renderPage = () =>
  renderWithQuery(
    <>
      <RulesPage />
      <ConfirmHost />
    </>,
  );

beforeEach(() => {
  vi.clearAllMocks();
  mocked.rulesView.mockResolvedValue(rulesView());
});

describe("RulesPage", () => {
  describe("rule list", () => {
    it("lists each group with its rules, their detail and an Edit… button", async () => {
      mocked.rulesView.mockResolvedValue(
        rulesView({
          groups: [
            { title: "Ignore", rules: [ruleView()] },
            { title: "Assign item", rules: [ruleView({ id: "rule-2", label: "Bank text contains CLOUDBOX", detail: "→ assign item KZ 169 · 10 matches" })] },
          ],
        }),
      );
      renderPage();

      expect(await screen.findByRole("heading", { name: "Ignore" })).toBeTruthy();
      expect(screen.getByRole("heading", { name: "Assign item" })).toBeTruthy();
      expect(screen.getByText("Bank text contains ALPENMARKT")).toBeTruthy();
      expect(screen.getByText("→ ignore · 3 matches · last 7 Nov")).toBeTruthy();
      expect(screen.getByText("→ assign item KZ 169 · 10 matches")).toBeTruthy();
      expect(screen.getAllByRole("button", { name: "Edit…" })).toHaveLength(2);
    });

    it("shows only the Add group when there are no rules", async () => {
      mocked.rulesView.mockResolvedValue(rulesView({ groups: [] }));
      renderPage();

      expect(await screen.findByRole("button", { name: "New Rule…" })).toBeTruthy();
      expect(screen.getByRole("button", { name: "Re-run…" })).toBeTruthy();
      expect(screen.queryByRole("button", { name: "Edit…" })).toBeNull();
    });
  });

  describe("search", () => {
    const searchable = () =>
      mocked.rulesView.mockResolvedValue(
        rulesView({
          groups: [
            {
              title: "Ignore",
              rules: [
                ruleView({ id: "rule-1", label: "Bank text contains ALPENMARKT", detail: "→ ignore · mentions cloud" }),
                ruleView({ id: "rule-2", label: "Cloud storage payments", detail: "→ ignore" }),
                ruleView({ id: "rule-3", label: "Bank text contains BIOHOF", detail: "→ ignore" }),
              ],
            },
            { title: "Assign item", rules: [ruleView({ id: "rule-4", label: "Bank text contains CLOUDBOX", detail: "→ assign item KZ 169" })] },
          ],
        }),
      );
    const search = async (query: string) => {
      await screen.findByRole("heading", { name: "Ignore" });
      await userEvent.type(screen.getByRole("searchbox", { name: "Search rules" }), query);
    };

    it("narrows the rules to those whose label or detail match", async () => {
      searchable();
      renderPage();

      await search("cloud");

      expect(screen.getByText("Cloud storage payments")).toBeTruthy();
      expect(screen.getByText("Bank text contains ALPENMARKT")).toBeTruthy();
      expect(screen.getByText("Bank text contains CLOUDBOX")).toBeTruthy();
      expect(screen.queryByText("Bank text contains BIOHOF")).toBeNull();
    });

    it("keeps the rules in their own order instead of the best match first", async () => {
      searchable();
      renderPage();

      await search("cloud");

      const detailMatch = screen.getByText("Bank text contains ALPENMARKT");
      const labelMatch = screen.getByText("Cloud storage payments");
      expect(detailMatch.compareDocumentPosition(labelMatch) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });

    it("hides a group without a match", async () => {
      searchable();
      renderPage();

      await search("biohof");

      expect(screen.getByRole("heading", { name: "Ignore" })).toBeTruthy();
      expect(screen.queryByRole("heading", { name: "Assign item" })).toBeNull();
    });

    it("keeps the Add group with New Rule… and Re-run…", async () => {
      searchable();
      renderPage();

      await search("biohof");

      expect(screen.getByRole("button", { name: "New Rule…" })).toBeTruthy();
      expect(screen.getByRole("button", { name: "Re-run…" })).toBeTruthy();
    });

    it("says so when no rule matches, without listing any rule", async () => {
      searchable();
      renderPage();

      await search("zzq");

      expect(screen.getByText("No rule matches “zzq”")).toBeTruthy();
      expect(screen.queryByRole("button", { name: "Edit…" })).toBeNull();
      expect(screen.getByRole("button", { name: "New Rule…" })).toBeTruthy();
    });

    it("lists every rule again when the query is cleared", async () => {
      searchable();
      renderPage();
      await search("biohof");

      await userEvent.clear(screen.getByRole("searchbox", { name: "Search rules" }));

      expect(screen.getAllByRole("button", { name: "Edit…" })).toHaveLength(4);
    });

    it("clears the query on Escape", async () => {
      searchable();
      renderPage();
      await search("biohof");

      await userEvent.keyboard("{Escape}");

      expect(screen.getByRole("searchbox", { name: "Search rules" })).toHaveValue("");
      expect(screen.getAllByRole("button", { name: "Edit…" })).toHaveLength(4);
    });
  });

  describe("sheets", () => {
    it("opens an empty New Rule sheet from New Rule…", async () => {
      renderPage();

      await userEvent.click(await screen.findByRole("button", { name: "New Rule…" }));

      expect(screen.getByRole("dialog", { name: "New Rule" })).toBeTruthy();
      expect(screen.getByLabelText<HTMLInputElement>("Bank text contains").value).toBe("");
    });

    it("opens the Edit Rule sheet prefilled from the rule whose Edit… is clicked", async () => {
      mocked.rulesView.mockResolvedValue(rulesView({ groups: [{ title: "Ignore", rules: [ruleView({ form: ruleForm({ contains: ["BILLA", "SPAR"] }) })] }] }));
      renderPage();

      await userEvent.click(await screen.findByRole("button", { name: "Edit…" }));

      expect(screen.getByRole("dialog", { name: "Edit Rule" })).toBeTruthy();
      expect(screen.getByLabelText<HTMLInputElement>("Bank text contains").value).toBe("BILLA, SPAR");
    });

    it("closes the sheet on Cancel", async () => {
      renderPage();
      await userEvent.click(await screen.findByRole("button", { name: "New Rule…" }));

      await userEvent.click(screen.getByRole("button", { name: "Cancel" }));

      expect(screen.queryByRole("dialog")).toBeNull();
    });
  });

  describe("Re-run…", () => {
    it("asks first, then applies the rules and toasts the result", async () => {
      mocked.rulesRerun.mockResolvedValue("Rules applied · 4 lines changed");
      renderPage();
      await userEvent.click(await screen.findByRole("button", { name: "Re-run…" }));
      expect(mocked.rulesRerun).not.toHaveBeenCalled();
      expect(screen.getByRole("alertdialog", { name: "Apply the rules again?" })).toBeTruthy();

      await userEvent.click(screen.getByRole("button", { name: "Re-run" }));

      await vi.waitFor(() => expect(messages()).toEqual(["Rules applied · 4 lines changed"]));
    });

    it("does nothing when the question is cancelled", async () => {
      renderPage();
      await userEvent.click(await screen.findByRole("button", { name: "Re-run…" }));

      await userEvent.click(screen.getByRole("button", { name: "Cancel" }));

      expect(mocked.rulesRerun).not.toHaveBeenCalled();
      expect(messages()).toEqual([]);
    });

    it("keeps the question open with Rust's message and no toast when the re-run fails", async () => {
      mocked.rulesRerun.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      renderPage();
      await userEvent.click(await screen.findByRole("button", { name: "Re-run…" }));

      await userEvent.click(screen.getByRole("button", { name: "Re-run" }));

      expect(await within(screen.getByRole("alertdialog")).findByText("Disk full")).toBeTruthy();
      expect(messages()).toEqual([]);
    });
  });
});
