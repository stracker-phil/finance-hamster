import { screen, waitFor, within } from "@testing-library/react";
import { shownToasts } from "@burrow/ui";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api } from "../../api";
import { ConfirmHost } from "../../components/ConfirmSheet";
import { COMMAND_LIST } from "../../test/commands";
import { renderWithQuery } from "../../test/renderWithQuery";
import { SETTINGS_PAGES } from "./index";
import { ShortcutsPage } from "./ShortcutsPage";

const mocked = vi.mocked(api, true);

const renderPage = () =>
  renderWithQuery(
    <>
      <ShortcutsPage />
      <ConfirmHost />
    </>,
  );

const recorder = (title: string) => screen.getByRole("button", { name: `Shortcut for ${title}` });
const filter = () => screen.getByRole("searchbox", { name: "Search shortcuts" });

const startRecording = async (title: string) => {
  await screen.findByText(title);
  await userEvent.click(recorder(title));
};

describe("ShortcutsPage", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mocked.listCommands.mockResolvedValue(COMMAND_LIST);
    mocked.keybindingCheck.mockResolvedValue(undefined);
    mocked.keybindingSet.mockResolvedValue(undefined);
    mocked.keybindingReassign.mockResolvedValue(undefined);
    mocked.keybindingReset.mockResolvedValue(undefined);
    mocked.menuKeysPause.mockResolvedValue(undefined);
  });

  describe("listing", () => {
    it("lists each command with its shortcut under In every window, without showing its id", async () => {
      renderPage();

      expect(await screen.findByText("Go to Subscriptions")).toBeTruthy();
      expect(screen.getByRole("heading", { name: "In every window" })).toBeTruthy();
      expect(screen.getByText("⌘2")).toBeTruthy();
      expect(screen.getByText("⌘,")).toBeTruthy();
      expect(screen.queryByText("go:subscriptions")).toBeNull();
    });

    it("has a group heading for every shortcuts row of the Settings search index", async () => {
      const page = SETTINGS_PAGES.find((p) => p.id === "shortcuts");
      renderPage();
      await screen.findByText("Go to Today");

      expect(page?.rows?.length).toBeGreaterThan(0);
      for (const row of page?.rows ?? []) expect(screen.getByRole("heading", { name: row.title })).toBeTruthy();
    });

    it("shows None for a command without a shortcut", async () => {
      renderPage();

      expect(await screen.findByText("Import Statement…")).toBeTruthy();
      expect(screen.getAllByText("None")).toHaveLength(1);
    });

    it("lists the Review page's single keys as read-only", async () => {
      renderPage();

      expect(await screen.findByRole("heading", { name: "On the Review page" })).toBeTruthy();
      expect(screen.getByText("ANV / Subscription / Ignore")).toBeTruthy();
      expect(screen.getByText(/^A\s+S\s+I$/)).toBeTruthy();
      expect(screen.getByText("Skip")).toBeTruthy();
      expect(screen.getByText("J")).toBeTruthy();
      expect(screen.queryByRole("button", { name: "Shortcut for Skip" })).toBeNull();
    });

    it("lists the fixed keys of every page, read-only, under On every page", async () => {
      renderPage();

      await screen.findByRole("heading", { name: "On every page" });

      expect(screen.getByText("Leave a nested page or a field")).toBeTruthy();
      expect(screen.getByText("⎋")).toBeTruthy();
      expect(screen.getByText("Next / previous row")).toBeTruthy();
      expect(screen.getByText("↓ J / ↑ K")).toBeTruthy();
      expect(screen.getByText("Previous / next item of the stepper")).toBeTruthy();
      expect(screen.getByText("← H P / → L N")).toBeTruthy();
      expect(screen.getByText("Pick a tab or view by its place")).toBeTruthy();
      expect(screen.getByText("⌥1–⌥9")).toBeTruthy();
      expect(screen.queryByRole("button", { name: "Shortcut for Next / previous row" })).toBeNull();
    });

    it("lists the plan answers and the confirming key of the Review page too", async () => {
      renderPage();

      await screen.findByRole("heading", { name: "On the Review page" });

      expect(screen.getByText("Plan changed? New price / This once / No")).toBeTruthy();
      expect(screen.getByText("U O N")).toBeTruthy();
      expect(screen.getByText("Confirm the choice")).toBeTruthy();
      expect(screen.getByText("↩")).toBeTruthy();
    });
  });

  describe("search", () => {
    it.each([
      ["title", "subscriptions", "Go to Subscriptions"],
      ["id", "statement:import", "Import Statement…"],
    ])("filters the commands by their %s", async (_by, query, kept) => {
      renderPage();
      await screen.findByText("Go to Today");

      await userEvent.type(filter(), query);

      expect(screen.getByText(kept)).toBeTruthy();
      expect(screen.queryByText("Go to Today")).toBeNull();
      expect(screen.queryByText("Command Palette")).toBeNull();
    });

    it("keeps the commands in their own order instead of the best match first", async () => {
      mocked.listCommands.mockResolvedValue([
        { id: "app:settings", title: "Open Settings", shortcut: "⌘,", binding: "Mod+,", defaultBinding: "Mod+," },
        { id: "settings:search", title: "Settings Search", shortcut: null, binding: null, defaultBinding: null },
      ]);
      renderPage();
      await screen.findByText("Open Settings");

      await userEvent.type(filter(), "sett");

      const order = screen.getAllByRole("button", { name: /^Shortcut for / }).map((b) => b.getAttribute("aria-label"));
      expect(order).toEqual(["Shortcut for Open Settings", "Shortcut for Settings Search"]);
    });

    it("filters the fixed keys too and drops the groups left without a match", async () => {
      renderPage();
      await screen.findByText("Go to Today");

      await userEvent.type(filter(), "stepper");

      expect(screen.getByText("Previous / next item of the stepper")).toBeTruthy();
      expect(screen.queryByText("Next / previous row")).toBeNull();
      expect(screen.queryByRole("heading", { name: "On the Review page" })).toBeNull();
    });

    it("says no command matches when nothing fits", async () => {
      renderPage();
      await screen.findByText("Go to Today");

      await userEvent.type(filter(), "zzz");

      expect(screen.getByText("No command matches “zzz”")).toBeTruthy();
      expect(screen.queryByText("Go to Today")).toBeNull();
    });

    it("clears the filter on Escape", async () => {
      renderPage();
      await screen.findByText("Go to Today");
      await userEvent.type(filter(), "zzz");

      await userEvent.keyboard("{Escape}");

      expect(filter()).toHaveValue("");
      expect(screen.getByText("Go to Today")).toBeTruthy();
    });
  });

  describe("recording a shortcut", () => {
    it("names the recorder for what it waits for and rests the menu keys meanwhile", async () => {
      renderPage();
      await startRecording("Go to Today");

      expect(screen.getByRole("button", { name: "Press the new shortcut for Go to Today" })).toHaveTextContent("Type shortcut…");
      await waitFor(() => expect(mocked.menuKeysPause).toHaveBeenCalledWith(true));

      await userEvent.keyboard("{Escape}");

      expect(screen.getByRole("button", { name: "Shortcut for Go to Today" })).toHaveTextContent("⌘1");
      await waitFor(() => expect(mocked.menuKeysPause).toHaveBeenLastCalledWith(false));
    });

    it.each([
      ["⌘⇧K", "{Meta>}{Shift>}k{/Shift}{/Meta}", "Mod+Shift+K"],
      ["⌘Space", "{Meta>} {/Meta}", "Mod+Space"],
      ["⌘⌥K by the key, not by the character ⌥ composes", "{Meta>}{Alt>}k{/Alt}{/Meta}", "Mod+Alt+K"],
      ["⌥3 by its key, not by the character the modifier produces", "{Alt>}3{/Alt}", "Alt+3"],
    ])("saves %s as an accelerator after Rust accepted it", async (_name, keys, binding) => {
      renderPage();
      await startRecording("Go to Today");

      await userEvent.keyboard(keys);

      await waitFor(() => expect(mocked.keybindingSet).toHaveBeenCalledWith("go:today", binding));
      expect(mocked.keybindingCheck).toHaveBeenCalledWith("go:today", binding);
    });

    it("keeps waiting while only a modifier is held", async () => {
      renderPage();
      await startRecording("Go to Today");

      await userEvent.keyboard("{Meta>}");

      expect(mocked.keybindingSet).not.toHaveBeenCalled();
      expect(screen.getByRole("button", { name: "Press the new shortcut for Go to Today" })).toBeTruthy();
    });

    it.each(["{Backspace}", "{Delete}"])("removes the shortcut on %s", async (key) => {
      renderPage();
      await startRecording("Go to Today");

      await userEvent.keyboard(key);

      await waitFor(() => expect(mocked.keybindingSet).toHaveBeenCalledWith("go:today", null));
    });

    it("cancels on Escape without changing anything", async () => {
      renderPage();
      await startRecording("Go to Today");

      await userEvent.keyboard("{Escape}");

      expect(mocked.keybindingSet).not.toHaveBeenCalled();
      expect(recorder("Go to Today")).toBeTruthy();
    });

    it("shows Rust's reason on the row and saves nothing when the check refuses the shortcut", async () => {
      mocked.keybindingCheck.mockRejectedValue({ kind: "invalid_input", message: "Shortcut needs a modifier", code: null });
      renderPage();
      await startRecording("Go to Today");

      await userEvent.keyboard("{Meta>}k{/Meta}");

      expect((await screen.findByRole("alert")).textContent).toBe("Shortcut needs a modifier");
      expect(mocked.keybindingSet).not.toHaveBeenCalled();
      expect(mocked.keybindingReassign).not.toHaveBeenCalled();
    });

    it("shows the error as a toast when saving is rejected", async () => {
      mocked.keybindingSet.mockRejectedValue({ kind: "io", message: "Keybindings file is read-only", code: null });
      renderPage();
      await startRecording("Go to Today");

      await userEvent.keyboard("{Alt>}3{/Alt}");

      await waitFor(() => expect(shownToasts().map((t) => [t.kind, t.message])).toEqual([["error", "Keybindings file is read-only"]]));
    });
  });

  describe("a shortcut another command already holds", () => {
    const recordTaken = async () => {
      renderPage();
      await startRecording("Go to Today");
      await userEvent.keyboard("{Meta>}k{/Meta}");
      return screen.findByRole("alertdialog", { name: "Reassign ⌘K?" });
    };

    it("asks before reassigning and names the command that loses it", async () => {
      const dialog = await recordTaken();

      expect(within(dialog).getByText(/Command Palette has this shortcut/)).toBeTruthy();
      expect(mocked.keybindingCheck).toHaveBeenCalledWith("go:today", "Mod+K");
      expect(mocked.keybindingSet).not.toHaveBeenCalled();
      expect(mocked.keybindingReassign).not.toHaveBeenCalled();
    });

    it("moves the shortcut to the command when Reassign is chosen", async () => {
      const dialog = await recordTaken();

      await userEvent.click(within(dialog).getByRole("button", { name: "Reassign" }));

      await waitFor(() => expect(mocked.keybindingReassign).toHaveBeenCalledWith("go:today", "Mod+K"));
      expect(mocked.keybindingSet).not.toHaveBeenCalled();
    });

    it("changes nothing when Cancel is chosen", async () => {
      const dialog = await recordTaken();

      await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));

      expect(screen.queryByRole("alertdialog")).toBeNull();
      expect(mocked.keybindingReassign).not.toHaveBeenCalled();
      expect(mocked.keybindingSet).not.toHaveBeenCalled();
    });

    it("changes nothing when Escape is pressed", async () => {
      await recordTaken();

      await userEvent.keyboard("{Escape}");

      await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
      expect(mocked.keybindingReassign).not.toHaveBeenCalled();
      expect(mocked.keybindingSet).not.toHaveBeenCalled();
    });

    it("shows the error as a toast when the reassignment is rejected", async () => {
      mocked.keybindingReassign.mockRejectedValue({ kind: "io", message: "Keybindings file is read-only", code: null });
      const dialog = await recordTaken();

      await userEvent.click(within(dialog).getByRole("button", { name: "Reassign" }));

      await waitFor(() => expect(shownToasts().map((t) => t.message)).toEqual(["Keybindings file is read-only"]));
    });
  });

  describe("Reset", () => {
    const changed = { ...COMMAND_LIST[0], binding: "Mod+Shift+1", shortcut: "⇧⌘1" };

    it("is offered only for commands whose shortcut differs from the default", async () => {
      mocked.listCommands.mockResolvedValue([changed, ...COMMAND_LIST.slice(1)]);
      renderPage();
      await screen.findByText("Open Settings");

      expect(screen.getAllByRole("button", { name: /^Reset / })).toHaveLength(1);
      expect(screen.getByRole("button", { name: "Reset Go to Today" })).toBeTruthy();
    });

    it("is not offered when no shortcut was changed", async () => {
      renderPage();
      await screen.findByText("Open Settings");

      expect(screen.queryByRole("button", { name: /^Reset / })).toBeNull();
    });

    it("restores the default shortcut of that command", async () => {
      mocked.listCommands.mockResolvedValue([changed]);
      renderPage();

      await userEvent.click(await screen.findByRole("button", { name: "Reset Go to Today" }));

      await waitFor(() => expect(mocked.keybindingReset).toHaveBeenCalledWith("go:today"));
      expect(mocked.keybindingSet).not.toHaveBeenCalled();
    });

    it("shows the error as a toast when the reset is rejected", async () => {
      mocked.listCommands.mockResolvedValue([changed]);
      mocked.keybindingReset.mockRejectedValue({ kind: "io", message: "Keybindings file is read-only", code: null });
      renderPage();

      await userEvent.click(await screen.findByRole("button", { name: "Reset Go to Today" }));

      await waitFor(() => expect(shownToasts().map((t) => t.message)).toEqual(["Keybindings file is read-only"]));
    });
  });

  describe("Remove", () => {
    it("is offered only for commands that have a shortcut", async () => {
      renderPage();
      await screen.findByText("Import Statement…");

      expect(screen.getAllByRole("button", { name: /^Remove shortcut for / })).toHaveLength(4);
      expect(screen.queryByRole("button", { name: "Remove shortcut for Import Statement…" })).toBeNull();
    });

    it("clears the shortcut of that command", async () => {
      renderPage();

      await userEvent.click(await screen.findByRole("button", { name: "Remove shortcut for Go to Today" }));

      await waitFor(() => expect(mocked.keybindingSet).toHaveBeenCalledWith("go:today", null));
    });
  });
});
