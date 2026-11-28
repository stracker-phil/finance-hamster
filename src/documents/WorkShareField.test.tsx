import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { choose, popUpOptions, popUpValue, withMenus } from "../test/popup";
import { WorkShareField } from "./WorkShareField";

const onSave = vi.fn();
const renderField = (share: number, defaultShare = 60, error?: string) => render(withMenus(<WorkShareField share={share} defaultShare={defaultShare} error={error} onSave={onSave} />));
const usualUse = () => screen.getByRole<HTMLInputElement>("switch", { name: "Usual use (60 % for work)" });
const sharePopUp = () => screen.queryByRole("button", { name: "Work share" });

beforeEach(() => {
  vi.clearAllMocks();
});

describe("WorkShareField", () => {
  describe("with the usual share", () => {
    it("has the usual use switch on and no work share pop-up", () => {
      renderField(60);

      expect(usualUse().checked).toBe(true);
      expect(sharePopUp()).toBeNull();
    });

    it("shows the pop-up with the current share when switched off, and saves nothing yet", async () => {
      renderField(60);

      await userEvent.click(usualUse());

      expect(usualUse().checked).toBe(false);
      expect(popUpValue("Work share")).toBe("60 %");
      expect(onSave).not.toHaveBeenCalled();
    });

    it("saves the share picked from the pop-up", async () => {
      renderField(60);
      await userEvent.click(usualUse());

      await choose(userEvent, "Work share", "80 %");

      expect(onSave).toHaveBeenCalledWith("80");
    });

    it("keeps the pop-up when the picked share equals the usual one", async () => {
      renderField(60);
      await userEvent.click(usualUse());

      await choose(userEvent, "Work share", "60 %");

      expect(usualUse().checked).toBe(false);
      expect(sharePopUp()).not.toBeNull();
    });
  });

  describe("with another share", () => {
    it("starts with the switch off and the pop-up showing the share", () => {
      renderField(80);

      expect(usualUse().checked).toBe(false);
      expect(popUpValue("Work share")).toBe("80 %");
    });

    it("saves the usual share and hides the pop-up when switched back on", async () => {
      renderField(80);

      await userEvent.click(usualUse());

      expect(onSave).toHaveBeenCalledWith("60");
      expect(usualUse().checked).toBe(true);
      expect(sharePopUp()).toBeNull();
    });
  });

  describe("options", () => {
    it("run from 10 % to 100 % in steps of ten", async () => {
      renderField(80);

      expect(await popUpOptions(userEvent, "Work share")).toEqual(["10 %", "20 %", "30 %", "40 %", "50 %", "60 %", "70 %", "80 %", "90 %", "100 %"]);
    });

    it("place a stored in-between share in order", async () => {
      renderField(75);

      expect(await popUpOptions(userEvent, "Work share")).toEqual(["10 %", "20 %", "30 %", "40 %", "50 %", "60 %", "70 %", "75 %", "80 %", "90 %", "100 %"]);
    });
  });

  it("shows the error as an alert", () => {
    renderField(60, 60, "A share between 0 and 100 %");

    expect(screen.getByRole("alert").textContent).toBe("A share between 0 and 100 %");
  });
});
