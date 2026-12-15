import { fireEvent, screen, waitFor } from "@testing-library/react";
import { shownToasts } from "@burrow/ui";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api } from "../../api";
import { setLanguage } from "../../i18n";
import { deletionView } from "../../test/documents";
import { fileCheck, fileProblem, lastFileCheck } from "../../test/integrity";
import { renderWithQuery } from "../../test/renderWithQuery";
import { settings } from "../../test/settings";
import { PrivacyPage } from "./PrivacyPage";

const mocked = vi.mocked(api, true);
const renderPage = () => renderWithQuery(<PrivacyPage />);

describe("PrivacyPage", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mocked.dataFolder.mockResolvedValue("/Users/demo/Library/Application Support/com.example.hamster/");
    mocked.showDataFolder.mockResolvedValue(undefined);
    mocked.runCommand.mockResolvedValue(undefined);
    mocked.getSettings.mockResolvedValue(settings());
    mocked.updateSettings.mockResolvedValue(settings());
    mocked.deletionLog.mockResolvedValue([]);
    mocked.backupIncluded.mockResolvedValue(null);
    mocked.filesLastCheck.mockResolvedValue(null);
    mocked.filesVerify.mockResolvedValue(fileCheck());
  });

  describe("Verify files", () => {
    it("explains the check and says it has not run since launch", async () => {
      renderWithQuery(<PrivacyPage />);

      expect(await screen.findByText(/Compares every PDF with its stored checksum\./)).toBeTruthy();
      expect(screen.getByText(/Not run since launch\./)).toBeTruthy();
    });

    it("reports that all files match after a clean run, with the day exactly as Rust formatted it", async () => {
      mocked.filesLastCheck.mockResolvedValue(lastFileCheck({ checked: 12, day: "3 Jan" }));
      renderWithQuery(<PrivacyPage />);

      expect(await screen.findByText("Last run: 3 Jan · all 12 files match.", { exact: false })).toBeTruthy();
      expect(screen.queryByText("Missing")).toBeNull();
      expect(screen.queryByText("Changed")).toBeNull();
    });

    it("reports how many files are missing or changed and lists each problem", async () => {
      mocked.filesLastCheck.mockResolvedValue(
        lastFileCheck({
          day: "13 Nov",
          checked: 12,
          problems: [
            fileProblem(),
            fileProblem({ trouble: "changed", file: "docs/inbox/statement-010-2026.pdf", what: "Statement · Private Nr. 010/2026" }),
          ],
        }),
      );
      renderWithQuery(<PrivacyPage />);

      expect(await screen.findByText("Last run: 13 Nov · 2 of 12 files missing or changed.", { exact: false })).toBeTruthy();
      expect(screen.getByText("Document · Demo Cloud Ltd invoice")).toBeTruthy();
      expect(screen.getByText("docs/2026/2026-11-09 Demo Cloud Ltd.pdf")).toBeTruthy();
      expect(screen.getByText("Missing")).toBeTruthy();
      expect(screen.getByText("Statement · Private Nr. 010/2026")).toBeTruthy();
      expect(screen.getByText("docs/inbox/statement-010-2026.pdf")).toBeTruthy();
      expect(screen.getByText("Changed")).toBeTruthy();
    });

    it("runs the check on Verify Now and stays disabled until it finishes", async () => {
      let finish: (check: ReturnType<typeof fileCheck>) => void = () => {};
      mocked.filesVerify.mockReturnValue(new Promise((resolve) => (finish = resolve)));
      renderWithQuery(<PrivacyPage />);

      await userEvent.click(screen.getByRole("button", { name: "Verify Now" }));

      expect(mocked.filesVerify).toHaveBeenCalled();
      expect(screen.getByRole("button", { name: "Verify Now" })).toBeDisabled();
      finish(fileCheck());
      await waitFor(() => expect(screen.getByRole("button", { name: "Verify Now" })).toBeEnabled());
    });

    it("shows the error as a toast when the check fails, and enables the button again", async () => {
      mocked.filesVerify.mockRejectedValue({ kind: "io", message: "Data folder unreadable", code: null });
      renderWithQuery(<PrivacyPage />);

      await userEvent.click(screen.getByRole("button", { name: "Verify Now" }));

      await waitFor(() => expect(shownToasts().map((t) => t.message)).toEqual(["Data folder unreadable"]));
      expect(screen.getByRole("button", { name: "Verify Now" })).toBeEnabled();
    });
  });

  it("shows the data folder path", async () => {
    renderWithQuery(<PrivacyPage />);

    expect(await screen.findByText("/Users/demo/Library/Application Support/com.example.hamster/")).toBeTruthy();
  });

  it("reveals the data folder in Finder", async () => {
    renderWithQuery(<PrivacyPage />);

    await userEvent.click(screen.getByRole("button", { name: "Show in Finder" }));

    expect(mocked.showDataFolder).toHaveBeenCalled();
  });

  it("shows the error as a toast when the folder cannot be shown", async () => {
    mocked.showDataFolder.mockRejectedValue({ kind: "not_found", message: "The folder is gone", code: null });
    renderWithQuery(<PrivacyPage />);

    await userEvent.click(screen.getByRole("button", { name: "Show in Finder" }));

    await waitFor(() => expect(shownToasts().map((t) => t.message)).toEqual(["The folder is gone"]));
  });

  describe("days in Archive before delete", () => {
    it("shows the configured days", async () => {
      mocked.getSettings.mockResolvedValue(settings({ archiveDays: 14 }));
      renderWithQuery(<PrivacyPage />);

      await waitFor(() => expect(screen.getByLabelText<HTMLInputElement>("Days in Archive before delete").value).toBe("14"));
    });

    it("saves a valid number of days on Return", async () => {
      renderPage();
      const field = screen.getByLabelText("Days in Archive before delete");

      await userEvent.clear(field);
      await userEvent.type(field, "30{Enter}");

      await waitFor(() => expect(mocked.updateSettings).toHaveBeenCalledWith({ archiveDays: 30 }));
    });

    it("saves a valid number of days on leaving the field", async () => {
      renderPage();
      const field = screen.getByLabelText("Days in Archive before delete");

      await userEvent.clear(field);
      await userEvent.type(field, "21");
      await userEvent.tab();

      await waitFor(() => expect(mocked.updateSettings).toHaveBeenCalledWith({ archiveDays: 21 }));
    });

    it("saves nothing while the number is still being typed", async () => {
      renderPage();
      const field = screen.getByLabelText("Days in Archive before delete");

      await userEvent.clear(field);
      await userEvent.type(field, "30");

      expect(mocked.updateSettings).not.toHaveBeenCalled();
    });

    it.each(["0", "-3", "2.5"])("asks for a whole number and saves nothing for %j", async (value) => {
      renderPage();
      const field = screen.getByLabelText("Days in Archive before delete");

      fireEvent.change(field, { target: { value } });
      await userEvent.click(field);
      await userEvent.tab();

      expect((await screen.findByRole("alert")).textContent).toBe("Enter a whole number.");
      expect(mocked.updateSettings).not.toHaveBeenCalled();
    });

    it("keeps the typed text under Rust's message when the setting is refused", async () => {
      mocked.updateSettings.mockRejectedValue({ kind: "invalid_input", message: "Archive days can't exceed 3650", code: null });
      renderPage();
      const field = screen.getByLabelText<HTMLInputElement>("Days in Archive before delete");

      await userEvent.clear(field);
      await userEvent.type(field, "9999{Enter}");

      expect((await screen.findByRole("alert")).textContent).toBe("Archive days can't exceed 3650");
      expect(field.value).toBe("9999");
      expect(shownToasts()).toEqual([]);
    });
  });

  describe("deletion log", () => {
    it("lists each deletion with its file, dates and reason", async () => {
      mocked.deletionLog.mockResolvedValue([deletionView()]);
      renderWithQuery(<PrivacyPage />);

      expect(await screen.findByText("Sample Books")).toBeTruthy();
      expect(screen.getByText("sample-books.pdf · Added 2 Mar 2026 · deleted 13 Nov 2026 · Scanned twice")).toBeTruthy();
      expect(screen.queryByText("Nothing deleted")).toBeNull();
    });

    it("says nothing was deleted when the log is empty", async () => {
      renderWithQuery(<PrivacyPage />);

      expect(await screen.findByText("Nothing deleted")).toBeTruthy();
    });
  });

  describe("Time Machine backup", () => {
    it.each([
      [true, "Included", "The data folder is included in your backups."],
      [false, "Excluded", "The data folder is excluded from your backups."],
      [null, "Unknown", "Time Machine isn't set up, or can't be asked."],
    ])("for %s shows %s", async (included, label, description) => {
      mocked.backupIncluded.mockResolvedValue(included);
      renderWithQuery(<PrivacyPage />);

      expect(await screen.findByText(label)).toBeTruthy();
      expect(screen.getByText("Time Machine")).toBeTruthy();
      expect(screen.getByText(description)).toBeTruthy();
    });
  });

  describe("usage log", () => {
    const recordSwitch = () => screen.findByRole("switch", { name: "Record usage" });

    it("records usage by default", async () => {
      renderPage();

      expect(await recordSwitch()).toBeChecked();
    });

    it("shows the switch off once the settings say usage is not recorded", async () => {
      mocked.getSettings.mockResolvedValue(settings({ recordUsage: false }));
      renderPage();

      await waitFor(async () => expect(await recordSwitch()).not.toBeChecked());
    });

    it.each([
      [true, false],
      [false, true],
    ])("saves recordUsage as %s switched to %s", async (current, next) => {
      mocked.getSettings.mockResolvedValue(settings({ recordUsage: current }));
      renderPage();
      await waitFor(async () => {
        const toggle = await recordSwitch();
        if (current) expect(toggle).toBeChecked();
        else expect(toggle).not.toBeChecked();
      });

      await userEvent.click(await recordSwitch());

      await waitFor(() => expect(mocked.updateSettings).toHaveBeenCalledWith({ recordUsage: next }));
    });

    it("asks Rust to show the usage log when Show Usage Log is clicked", async () => {
      renderPage();

      await userEvent.click(screen.getByRole("button", { name: "Show Usage Log" }));

      expect(mocked.runCommand).toHaveBeenCalledWith("app:usage-log");
    });

    it("shows the error as a toast when the usage log cannot be shown", async () => {
      mocked.runCommand.mockRejectedValue({ kind: "not_found", message: "No usage log yet", code: null });
      renderPage();

      await userEvent.click(screen.getByRole("button", { name: "Show Usage Log" }));

      await waitFor(() => expect(shownToasts().map((t) => t.message)).toEqual(["No usage log yet"]));
    });

    it("writes the switch and the button in German", async () => {
      setLanguage("de");
      renderPage();

      expect(await screen.findByRole("switch", { name: "Nutzung aufzeichnen" })).toBeTruthy();
      expect(screen.getByRole("button", { name: "Nutzungsprotokoll anzeigen" })).toBeTruthy();
    });
  });

  it("states that the only internet access is for ECB rates", () => {
    renderWithQuery(<PrivacyPage />);

    expect(screen.getByText("Internet access")).toBeTruthy();
    expect(screen.getByText("ECB rates only")).toBeTruthy();
    expect(screen.queryByText("None")).toBeNull();
  });
});
