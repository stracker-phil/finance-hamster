import { toast } from "@burrow/ui";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api } from "../../api";
import { confirm } from "../../components/ConfirmSheet";
import { createQueryClient } from "../../queries/queryClient";
import { SETTINGS_PAGES } from "../../settings/pages";
import { account } from "../../test/accounts";
import { events } from "../../test/apiMock";
import { rulesOverview, rulesYear, rulesYearView } from "../../test/rules";
import { settings } from "../../test/settings";
import { SettingsApp } from "./SettingsApp";

const mocked = vi.mocked(api, true);
const FIRST_PAGE = SETTINGS_PAGES[0].title;

const renderSettings = () => render(<SettingsApp client={createQueryClient()} />);
const pageTitle = () => screen.getByRole("heading", { level: 2 }).textContent;
const nav = () => within(screen.getByRole("navigation", { name: "Settings pages" }));
const search = () => screen.getByRole("searchbox", { name: "Search settings" });

async function emitOpenSettings(id: string) {
  await waitFor(() => expect(events.listening("open_settings")).toBeGreaterThan(0));
  events.emit("open_settings", id);
}

describe("SettingsApp", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    window.history.replaceState(null, "", "/");
    mocked.listen.mockImplementation(events.listen);
    mocked.getSettings.mockResolvedValue(settings());
    mocked.listAccounts.mockResolvedValue([account()]);
    mocked.listCommands.mockResolvedValue([]);
    mocked.rulesOverview.mockResolvedValue(rulesOverview([rulesYear()]));
    mocked.rulesYear.mockResolvedValue(rulesYearView());
    mocked.yearCategories.mockResolvedValue([]);
    delete document.documentElement.dataset.scheme;
    delete document.documentElement.dataset.accent;
  });

  describe("navigation", () => {
    it("lists the pages under the App heading", () => {
      renderSettings();

      const group = within(screen.getByRole("group", { name: "App" }));
      const labels = group.getAllByRole("button").map((b) => b.textContent);
      expect(labels).toEqual(["Reminders", "Privacy & Data", "Appearance", "Shortcuts", "Status", "About"]);
    });

    it("shows the first page by default", () => {
      renderSettings();

      expect(pageTitle()).toBe(FIRST_PAGE);
      expect(nav().getByRole("button", { name: FIRST_PAGE }).getAttribute("aria-current")).toBe("page");
    });

    it("shows Rules as the first page, in the Finance group", () => {
      renderSettings();

      expect(pageTitle()).toBe("Rules");
      const labels = within(screen.getByRole("group", { name: "Finance" })).getAllByRole("button").map((b) => b.textContent);
      expect(labels).toEqual(["Rules", "Vendors", "Accounts", "Tax Rules"]);
    });

    it("asks for confirmation in the Settings window when Re-run… is clicked", async () => {
      renderSettings();

      await userEvent.click(await screen.findByRole("button", { name: "Re-run…" }));

      expect(screen.getByRole("alertdialog", { name: "Apply the rules again?" })).toBeTruthy();
    });

    it("opens the page named by ?page= in the location", () => {
      window.history.replaceState(null, "", "/?page=appearance");

      renderSettings();

      expect(pageTitle()).toBe("Appearance");
    });

    it("opens the page that holds the row named by ?page=", () => {
      window.history.replaceState(null, "", "/?page=original-currency");

      renderSettings();

      expect(pageTitle()).toBe("Appearance");
    });

    it.each([
      ["status-files", "Status"],
      ["verify-files", "Privacy & Data"],
      ["about-version", "About"],
    ])("opens the page of the row id %s named by ?page=", (row, title) => {
      window.history.replaceState(null, "", `/?page=${row}`);

      renderSettings();

      expect(pageTitle()).toBe(title);
    });

    it("opens the page of a row id that an open_settings event names", async () => {
      renderSettings();

      await emitOpenSettings("status-files");

      expect(pageTitle()).toBe("Status");
    });

    it("shows the first page for an unknown ?page=", () => {
      window.history.replaceState(null, "", "/?page=nowhere");

      renderSettings();

      expect(pageTitle()).toBe(FIRST_PAGE);
    });

    describe("a tax year", () => {
      it("opens its rules one level down with a back button when ?page= names taxrules/<year>", async () => {
        window.history.replaceState(null, "", "/?page=taxrules/2026");

        renderSettings();

        expect(pageTitle()).toBe("Tax Rules 2026");
        expect(screen.getByRole("button", { name: "Back to Tax Rules" })).toBeTruthy();
        expect(nav().getByRole("button", { name: "Tax Rules" }).getAttribute("aria-current")).toBe("page");
        expect(await screen.findByLabelText("Home office limit")).toBeTruthy();
        expect(mocked.rulesYear).toHaveBeenCalledWith(2026);
      });

      it("opens it when its row on the Tax Rules page is clicked, and the back button returns to the page", async () => {
        renderSettings();
        await userEvent.click(nav().getByRole("button", { name: "Tax Rules" }));

        await userEvent.click(await screen.findByRole("button", { name: /^2026/ }));

        expect(pageTitle()).toBe("Tax Rules 2026");
        await userEvent.click(screen.getByRole("button", { name: "Back to Tax Rules" }));
        expect(pageTitle()).toBe("Tax Rules");
        expect(screen.queryByRole("button", { name: /^Back to/ })).toBeNull();
      });

      it("opens it when an open_settings event names taxrules/<year>", async () => {
        renderSettings();

        await emitOpenSettings("taxrules/2026");

        expect(pageTitle()).toBe("Tax Rules 2026");
      });
    });

    describe("the row an id names", () => {
      beforeEach(() => {
        Element.prototype.scrollIntoView = vi.fn();
      });
      afterEach(() => {
        Reflect.deleteProperty(Element.prototype, "scrollIntoView");
      });

      it("is washed on its page when ?page= names it", async () => {
        window.history.replaceState(null, "", "/?page=verify-files");

        renderSettings();

        await waitFor(() => expect(document.querySelector('[data-anchor="verify-files"]')?.hasAttribute("data-found")).toBe(true));
      });

      it("is washed again when an open_settings event names it", async () => {
        renderSettings();

        await emitOpenSettings("about-data-folder");

        await waitFor(() => expect(document.querySelector('[data-anchor="about-data-folder"]')?.hasAttribute("data-found")).toBe(true));
      });
    });

    it("opens a page when its nav row is clicked", async () => {
      renderSettings();

      await userEvent.click(nav().getByRole("button", { name: "Shortcuts" }));

      expect(pageTitle()).toBe("Shortcuts");
      expect(nav().getByRole("button", { name: "Shortcuts" }).getAttribute("aria-current")).toBe("page");
    });

    it("switches page when an open_settings event arrives", async () => {
      renderSettings();

      await emitOpenSettings("about");

      expect(pageTitle()).toBe("About");
    });
  });

  describe("profile", () => {
    it("names the active profile in the foot of the page list", async () => {
      mocked.profilesList.mockResolvedValue({ active: "p2", profiles: [{ id: "p1", name: "Private" }, { id: "p2", name: "Side Business" }] });

      renderSettings();

      const status = await screen.findByRole("status", { name: "Settings of the profile Side Business" });
      expect(status.textContent).toBe("Side Business");
    });

    it("stays after the hits while searching", async () => {
      mocked.profilesList.mockResolvedValue({ active: "p2", profiles: [{ id: "p1", name: "Private" }, { id: "p2", name: "Side Business" }] });
      renderSettings();
      await screen.findByRole("status", { name: "Settings of the profile Side Business" });

      await userEvent.type(search(), "dark");

      expect(nav().getByRole("status", { name: "Settings of the profile Side Business" })).toBeTruthy();
    });
  });

  describe("search", () => {
    it("finds a row by its title in the other language and opens its page", async () => {
      renderSettings();

      await userEvent.type(search(), "Sprache");
      await userEvent.click(nav().getByRole("button", { name: "Language, Appearance" }));

      expect(pageTitle()).toBe("Appearance");
    });

    it("finds a page by its title in the other language", async () => {
      renderSettings();

      await userEvent.type(search(), "Erinnerungen");

      expect(nav().getByRole("button", { name: "Reminders" })).toBeTruthy();
    });

    it("finds a row by one of its keywords", async () => {
      renderSettings();

      await userEvent.type(search(), "kennzahl");

      expect(nav().getAllByRole("button").map((b) => b.getAttribute("aria-label"))).toContain("Tax years, Tax Rules");
    });

    it("lists the pages and rows that match, naming a row with its page", async () => {
      renderSettings();

      await userEvent.type(search(), "dark");

      expect(nav().getAllByRole("button").map((b) => b.getAttribute("aria-label"))).toEqual(["Mode, Appearance"]);
    });

    it("opens the page of a result when it is clicked", async () => {
      renderSettings();
      await userEvent.type(search(), "dark");

      await userEvent.click(nav().getByRole("button", { name: "Mode, Appearance" }));

      expect(pageTitle()).toBe("Appearance");
    });

    it("opens the first result on Enter", async () => {
      renderSettings();

      await userEvent.type(search(), "dark{Enter}");

      expect(pageTitle()).toBe("Appearance");
    });

    it("says No Results when nothing matches and Enter opens nothing", async () => {
      renderSettings();

      await userEvent.type(search(), "zzzz{Enter}");

      expect(screen.getByText("No Results")).toBeTruthy();
      expect(pageTitle()).toBe(FIRST_PAGE);
    });

    it("brings back the page list when the search is cleared", async () => {
      renderSettings();
      await userEvent.type(search(), "dark");

      await userEvent.clear(search());

      expect(nav().getByRole("button", { name: "Status" })).toBeTruthy();
    });
  });

  describe("overlays", () => {
    it("shows a toast in the Settings window", async () => {
      renderSettings();

      act(() => {
        toast("error", "Disk full");
      });

      expect((await screen.findByRole("alert")).textContent).toContain("Disk full");
    });

    it("shows a question asked with confirm() in the Settings window", async () => {
      renderSettings();

      let answer!: Promise<boolean>;
      act(() => {
        answer = confirm({ title: "Delete the rule?", text: "It can be undone.", action: "Delete" });
      });

      expect(screen.getByRole("alertdialog", { name: "Delete the rule?" })).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "Delete" }));
      expect(await answer).toBe(true);
    });

    it("writes the toast and the question in German when the language is German", async () => {
      mocked.getSettings.mockResolvedValue(settings({ language: "de" }));
      renderSettings();
      await screen.findByRole("heading", { level: 2, name: "Regeln" });

      act(() => {
        toast("error", "Disk full");
        void confirm({ title: "Regel löschen?", text: "Das lässt sich rückgängig machen.", action: "Löschen" });
      });

      expect(screen.getByRole("alert").textContent).toContain("Etwas ist schiefgelaufen");
      expect(screen.getByRole("button", { name: "Schließen" })).toBeTruthy();
      expect(screen.getByRole("button", { name: "Abbrechen" })).toBeTruthy();
    });
  });

  describe("look", () => {
    it("applies the saved appearance and accent to the window", async () => {
      mocked.getSettings.mockResolvedValue(settings({ appearance: "dark", accent: "teal" }));

      renderSettings();

      await waitFor(() => expect(document.documentElement.dataset.scheme).toBe("dark"));
      expect(document.documentElement.dataset.accent).toBe("teal");
    });

    it("applies the new accent when the settings changed event fires", async () => {
      renderSettings();
      await waitFor(() => expect(document.documentElement.dataset.accent).toBe("system"));

      mocked.getSettings.mockResolvedValue(settings({ accent: "red" }));
      await waitFor(() => expect(events.listening("settings_changed")).toBeGreaterThan(0));
      events.emit("settings_changed", null);

      await waitFor(() => expect(document.documentElement.dataset.accent).toBe("red"));
    });
  });
});
