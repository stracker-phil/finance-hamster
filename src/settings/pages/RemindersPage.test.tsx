import { fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api } from "../../api";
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
    mocked.subscriptionsView.mockResolvedValue(subscriptionsView());
  });

  it("groups the rows under Subscriptions, Statements and Tax year", () => {
    renderWithQuery(<RemindersPage />);

    expect(screen.getByText("Subscriptions")).toBeTruthy();
    expect(screen.getByText("Statements")).toBeTruthy();
    expect(screen.getByText("Tax year")).toBeTruthy();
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

    it.each(["0", "-3", ""])("ignores %j on leaving the field", async (value) => {
      renderWithQuery(<RemindersPage />);

      fireEvent.change(screen.getByLabelText("Remind me to import after"), { target: { value } });
      await userEvent.click(screen.getByLabelText("Remind me to import after"));
      await userEvent.tab();

      expect(mocked.updateSettings).not.toHaveBeenCalled();
    });
  });
});
