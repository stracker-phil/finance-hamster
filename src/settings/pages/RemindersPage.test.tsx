import { fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api } from "../../api";
import { setLanguage } from "../../i18n";
import { renderWithQuery } from "../../test/renderWithQuery";
import { settings } from "../../test/settings";
import { subscriptionsView } from "../../test/subscriptions";
import { RemindersPage } from "./RemindersPage";

const mocked = vi.mocked(api, true);

describe("RemindersPage", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mocked.getSettings.mockResolvedValue(settings());
    mocked.updateSettings.mockResolvedValue(settings());
    mocked.notificationPermission.mockResolvedValue("persistent");
    mocked.subscriptionsView.mockResolvedValue(subscriptionsView());
  });

  it("groups the rows under Notifications, Subscriptions, Statements and Tax year", async () => {
    renderWithQuery(<RemindersPage />);

    await screen.findByText("Persistent notifications");
    expect(screen.getByText("Notifications")).toBeTruthy();
    expect(screen.getByText("Subscriptions")).toBeTruthy();
    expect(screen.getByText("Statements")).toBeTruthy();
    expect(screen.getByText("Tax year")).toBeTruthy();
  });

  describe("notifications", () => {
    afterEach(() => setLanguage("en"));

    it("tells that notifications are persistent and offers no button", async () => {
      renderWithQuery(<RemindersPage />);

      expect(await screen.findByText("Persistent notifications")).toBeTruthy();
      expect(screen.getByText("Each reminder stays until you dismiss it.")).toBeTruthy();
      expect(screen.queryByRole("button", { name: "Open System Settings" })).toBeNull();
      expect(screen.queryByRole("button", { name: "Allow Notifications" })).toBeNull();
    });

    it.each([
      ["temporary", "Notifications disappear on their own"],
      ["off", "Notifications are off"],
    ] as const)("says %s notifications and opens the System Settings from the button", async (permission, label) => {
      mocked.notificationPermission.mockResolvedValue(permission);
      renderWithQuery(<RemindersPage />);

      expect(await screen.findByText(label)).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "Open System Settings" }));

      expect(mocked.fixNotifications).toHaveBeenCalled();
      expect(screen.queryByRole("button", { name: "Allow Notifications" })).toBeNull();
    });

    it("asks to allow notifications that were never asked for", async () => {
      mocked.notificationPermission.mockResolvedValue("notAsked");
      renderWithQuery(<RemindersPage />);

      expect(await screen.findByText("Notifications not allowed yet")).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "Allow Notifications" }));

      expect(mocked.fixNotifications).toHaveBeenCalled();
      expect(screen.queryByRole("button", { name: "Open System Settings" })).toBeNull();
    });

    it("offers no button when macOS did not say how notifications are set", async () => {
      mocked.notificationPermission.mockResolvedValue("unknown");
      renderWithQuery(<RemindersPage />);

      expect(await screen.findByText("macOS didn’t say how Hamster’s notifications are set.")).toBeTruthy();
      expect(screen.queryByRole("button", { name: "Open System Settings" })).toBeNull();
      expect(screen.queryByRole("button", { name: "Allow Notifications" })).toBeNull();
    });

    it("falls back to the unknown state when the permission cannot be read", async () => {
      mocked.notificationPermission.mockRejectedValue({ kind: "io", message: "No answer", code: null });
      renderWithQuery(<RemindersPage />);

      expect(await screen.findByText("macOS didn’t say how Hamster’s notifications are set.")).toBeTruthy();
    });

    it("offers the System Settings in German", async () => {
      setLanguage("de");
      mocked.notificationPermission.mockResolvedValue("temporary");
      renderWithQuery(<RemindersPage />);

      expect(await screen.findByRole("button", { name: "Systemeinstellungen öffnen" })).toBeTruthy();
      expect(screen.getByText("Mitteilungen verschwinden von selbst")).toBeTruthy();
    });
  });

  describe("default reminder", () => {
    it("marks the current value pressed", async () => {
      mocked.getSettings.mockResolvedValue(settings({ defaultReminder: "one_day" }));
      renderWithQuery(<RemindersPage />);

      await waitFor(() => expect(screen.getByRole("button", { name: "1 day before" }).getAttribute("aria-pressed")).toBe("true"));
      expect(screen.getByRole("button", { name: "1 week before" }).getAttribute("aria-pressed")).toBe("false");
    });

    it("saves the chosen value", async () => {
      renderWithQuery(<RemindersPage />);

      await userEvent.click(await screen.findByRole("button", { name: "1 week before" }));

      await waitFor(() => expect(mocked.updateSettings).toHaveBeenCalledWith({ defaultReminder: "one_week" }));
    });

    it("offers the choices with the labels Rust sends", async () => {
      mocked.subscriptionsView.mockResolvedValue(
        subscriptionsView({
          reminders: [
            { value: "off", label: "Aus" },
            { value: "one_week", label: "1 Woche vorher" },
          ],
        }),
      );
      renderWithQuery(<RemindersPage />);

      expect(await screen.findByRole("button", { name: "1 Woche vorher" })).toBeTruthy();
      expect(screen.getByRole("button", { name: "Aus" })).toBeTruthy();
      expect(screen.queryByRole("button", { name: "1 week before" })).toBeNull();
    });
  });

  describe.each([
    ["Tell me when a price changes", "remindPriceChanges"],
    ["Tell me about gaps", "remindGaps"],
    ["Finish the previous month", "remindMonth"],
    ["Filing reminder", "remindFiling"],
    ["Before the year ends", "remindQuestions"],
  ] as const)("the %s switch", (label, field) => {
    it("reflects its setting", async () => {
      mocked.getSettings.mockResolvedValue(settings({ [field]: false }));
      renderWithQuery(<RemindersPage />);

      await waitFor(() => expect(screen.getByRole<HTMLInputElement>("switch", { name: new RegExp(label) }).checked).toBe(false));
    });

    it("turns the setting off when it is on", async () => {
      renderWithQuery(<RemindersPage />);

      await userEvent.click(screen.getByRole("switch", { name: new RegExp(label) }));

      await waitFor(() => expect(mocked.updateSettings).toHaveBeenCalledWith({ [field]: false }));
    });

    it("turns the setting on when it is off", async () => {
      mocked.getSettings.mockResolvedValue(settings({ [field]: false }));
      renderWithQuery(<RemindersPage />);
      await waitFor(() => expect(screen.getByRole<HTMLInputElement>("switch", { name: new RegExp(label) }).checked).toBe(false));

      await userEvent.click(screen.getByRole("switch", { name: new RegExp(label) }));

      await waitFor(() => expect(mocked.updateSettings).toHaveBeenCalledWith({ [field]: true }));
    });
  });

  describe("remind me to import after", () => {
    it("shows the configured days", async () => {
      renderWithQuery(<RemindersPage />);

      await waitFor(() => expect(screen.getByLabelText<HTMLInputElement>("Remind me to import after").value).toBe("30"));
    });

    it("saves a valid number of days on leaving the field", async () => {
      renderWithQuery(<RemindersPage />);

      await userEvent.clear(screen.getByLabelText("Remind me to import after"));
      await userEvent.type(screen.getByLabelText("Remind me to import after"), "45");
      await userEvent.tab();

      await waitFor(() => expect(mocked.updateSettings).toHaveBeenCalledWith({ importAfterDays: 45 }));
    });

    it("saves nothing while the number is still being typed", async () => {
      renderWithQuery(<RemindersPage />);

      await userEvent.clear(screen.getByLabelText("Remind me to import after"));
      await userEvent.type(screen.getByLabelText("Remind me to import after"), "45");

      expect(mocked.updateSettings).not.toHaveBeenCalled();
    });

    it("saves a valid number of days on Return", async () => {
      renderWithQuery(<RemindersPage />);

      await userEvent.clear(screen.getByLabelText("Remind me to import after"));
      await userEvent.type(screen.getByLabelText("Remind me to import after"), "14{Enter}");

      await waitFor(() => expect(mocked.updateSettings).toHaveBeenCalledWith({ importAfterDays: 14 }));
    });

    it.each(["0", "-3", "2.5"])("asks for a whole number and saves nothing for %j", async (value) => {
      renderWithQuery(<RemindersPage />);

      fireEvent.change(screen.getByLabelText("Remind me to import after"), { target: { value } });
      await userEvent.click(screen.getByLabelText("Remind me to import after"));
      await userEvent.tab();

      expect((await screen.findByRole("alert")).textContent).toBe("Enter a whole number.");
      expect(mocked.updateSettings).not.toHaveBeenCalled();
    });

    it("brings the saved days back when the field is emptied and left", async () => {
      renderWithQuery(<RemindersPage />);
      const field = screen.getByLabelText<HTMLInputElement>("Remind me to import after");

      await userEvent.clear(field);
      await userEvent.tab();

      expect(field.value).toBe("30");
      expect(mocked.updateSettings).not.toHaveBeenCalled();
    });

    it("keeps the typed text under Rust's message when the setting is refused", async () => {
      mocked.updateSettings.mockRejectedValue({ kind: "invalid_input", message: "Import reminder can't exceed 365 days", code: null });
      renderWithQuery(<RemindersPage />);
      const field = screen.getByLabelText<HTMLInputElement>("Remind me to import after");

      await userEvent.clear(field);
      await userEvent.type(field, "999{Enter}");

      expect((await screen.findByRole("alert")).textContent).toBe("Import reminder can't exceed 365 days");
      expect(field.value).toBe("999");
    });
  });
});
