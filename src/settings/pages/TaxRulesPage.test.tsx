import { screen, waitFor, within } from "@testing-library/react";
import { shownToasts } from "@burrow/ui";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api, type RulesImport, type RulesYear } from "../../api";
import { ConfirmHost } from "../../components/ConfirmSheet";
import { setLanguage } from "../../i18n";
import { renderWithQuery } from "../../test/renderWithQuery";
import { rulesOverview, rulesYear, rulesYearView } from "../../test/rules";
import { settings } from "../../test/settings";
import { TaxRulesPage, describeYear } from "./TaxRulesPage";

const mocked = vi.mocked(api, true);

const toasts = () => shownToasts().map((t) => ({ kind: t.kind, message: t.message }));

const CLOSED_2025 = rulesYear({ year: 2025, state: "closed", ruleset: "2025 v2" });

const found = (patch: Partial<RulesImport> = {}): RulesImport => ({ year: 2029, text: '{"year":2029}', replaces: false, problems: [], changes: [], ...patch });

function renderPage() {
  return renderWithQuery(
    <>
      <TaxRulesPage />
      <ConfirmHost />
    </>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.rulesOverview.mockResolvedValue(rulesOverview([rulesYear(), CLOSED_2025]));
  mocked.rulesYear.mockResolvedValue(rulesYearView());
  mocked.rulesStartNext.mockResolvedValue("Start 2027");
  mocked.getSettings.mockResolvedValue(settings());
  mocked.updateSettings.mockResolvedValue(settings());
});

describe("describeYear", () => {
  it.each<[string, Partial<RulesYear>, string]>([
    ["an open year on the built-in rules", {}, "Built-in rules 2026 v1 · open"],
    ["an open year on the owner's version", { source: "own", basedOn: "2026 v1" }, "Your version, based on 2026 v1 · open"],
    ["an owner's version without a base", { source: "own", basedOn: null }, "Your version · open"],
    ["a closed year", { state: "closed", ruleset: "2025 v2" }, "Built-in rules 2025 v2 · closed, frozen"],
    ["a year with a newer built-in version", { source: "own", basedOn: "2026 v1", builtinNewer: "2026 v2" }, "Your version, based on 2026 v1 · open · built-in 2026 v2 is newer"],
    [
      "a year whose newer built-in version can't be taken on",
      { source: "own", basedOn: "2026 v1", builtinNewer: "2026 v2", problems: ["items[0].kz is missing", "other"] },
      "Your version, based on 2026 v1 · open · built-in 2026 v2 can't be taken on: items[0].kz is missing",
    ],
    ["a year with unverified items", { unverified: 3 }, "Built-in rules 2026 v1 · open · 3 unverified"],
  ])("describes %s", (_name, patch, expected) => {
    expect(describeYear(rulesYear(patch))).toBe(expected);
  });
});

describe("TaxRulesPage", () => {
  describe("years", () => {
    it("lists each year with where its rules come from and its state", async () => {
      renderPage();

      expect(await screen.findByText("Built-in rules 2026 v1 · open")).toBeTruthy();
      expect(screen.getByText("Built-in rules 2025 v2 · closed, frozen")).toBeTruthy();
    });

    it("lists the years newest first as given", async () => {
      renderPage();
      await screen.findByText("Built-in rules 2026 v1 · open");

      const years = screen.getAllByRole("button", { name: /^20\d\d/ }).map((b) => b.textContent?.slice(0, 4));
      expect(years).toEqual(["2026", "2025"]);
    });
  });

  describe("start", () => {
    it("offers no Start row when there is no next year to begin", async () => {
      renderPage();
      await screen.findByText("Built-in rules 2026 v1 · open");

      expect(screen.queryByRole("button", { name: "Start…" })).toBeNull();
    });

    it("says it copies the newest year's rules when the next year has no built-in rules", async () => {
      mocked.rulesOverview.mockResolvedValue(rulesOverview([rulesYear()], { nextYear: 2027, nextIsBuiltin: false }));
      renderPage();

      expect(await screen.findByText("Start 2027")).toBeTruthy();
      expect(screen.getByText("Copies the rules of 2026. Check every value against the new year's forms.")).toBeTruthy();
    });

    it("says it uses the built-in rules when the next year has some", async () => {
      mocked.rulesOverview.mockResolvedValue(rulesOverview([rulesYear()], { nextYear: 2027, nextIsBuiltin: true }));
      renderPage();

      expect(await screen.findByText("Uses the rules built into Hamster.")).toBeTruthy();
    });

    it("puts the Start row above the years", async () => {
      mocked.rulesOverview.mockResolvedValue(rulesOverview([rulesYear(), CLOSED_2025], { nextYear: 2027, nextIsBuiltin: true }));
      renderPage();

      const start = await screen.findByText("Start 2027");
      const firstYear = screen.getByRole("button", { name: /^2026/ });
      expect(start.compareDocumentPosition(firstYear) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });

    describe("with a next year", () => {
      beforeEach(() => {
        mocked.rulesOverview.mockResolvedValue(rulesOverview([rulesYear()], { nextYear: 2027, nextIsBuiltin: true }));
      });

      it("asks before starting and starts the next year once confirmed", async () => {
        renderPage();
        await userEvent.click(await screen.findByRole("button", { name: "Start…" }));

        const confirm = await screen.findByRole("alertdialog", { name: "Start 2027" });
        expect(mocked.rulesStartNext).not.toHaveBeenCalled();
        await userEvent.click(within(confirm).getByRole("button", { name: "Start" }));

        await waitFor(() => expect(toasts()).toEqual([{ kind: "success", message: "Start 2027" }]));
        expect(mocked.rulesStartNext).toHaveBeenCalled();
      });

      it("starts nothing when the question is cancelled", async () => {
        renderPage();
        await userEvent.click(await screen.findByRole("button", { name: "Start…" }));

        const confirm = await screen.findByRole("alertdialog");
        await userEvent.click(within(confirm).getByRole("button", { name: "Cancel" }));

        expect(screen.queryByRole("alertdialog")).toBeNull();
        expect(mocked.rulesStartNext).not.toHaveBeenCalled();
      });

      it("keeps the question open with Rust's message and no toast when starting fails", async () => {
        mocked.rulesStartNext.mockRejectedValue({ kind: "invalid_input", message: "No rules for 2027", code: null });
        renderPage();
        await userEvent.click(await screen.findByRole("button", { name: "Start…" }));

        await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Start" }));

        expect(await within(screen.getByRole("alertdialog")).findByText("No rules for 2027")).toBeTruthy();
        expect(toasts()).toEqual([]);
      });
    });
  });

  describe("home office question", () => {
    afterEach(() => setLanguage("en"));

    const toggle = (name = /^Ask for home office days/) => screen.findByRole("switch", { name });

    it("shows the switch on under Questions when the setting is on", async () => {
      renderPage();

      expect(screen.getByText("Questions")).toBeTruthy();
      expect(((await toggle()) as HTMLInputElement).checked).toBe(true);
      expect(screen.getByText(/^Off for a job without home office:/)).toBeTruthy();
    });

    it("shows the switch off when the setting is off", async () => {
      mocked.getSettings.mockResolvedValue(settings({ homeOffice: false }));
      renderPage();

      await waitFor(async () => expect((await toggle() as HTMLInputElement).checked).toBe(false));
    });

    it.each([
      ["turning it off", true, false],
      ["turning it on", false, true],
    ])("saves the patch when %s", async (_name, initial, saved) => {
      mocked.getSettings.mockResolvedValue(settings({ homeOffice: initial }));
      renderPage();
      await waitFor(async () => expect((await toggle() as HTMLInputElement).checked).toBe(initial));

      await userEvent.click(await toggle());

      await waitFor(() => expect(mocked.updateSettings).toHaveBeenCalledWith({ homeOffice: saved }));
    });

    it("words the group and the switch in German", async () => {
      setLanguage("de");
      renderPage();

      expect(await toggle(/^Nach Homeoffice-Tagen fragen/)).toBeTruthy();
      expect(screen.getByText("Angaben")).toBeTruthy();
    });
  });

  describe("tax year report identity", () => {
    const name = () => screen.getByLabelText<HTMLInputElement>("Name");
    const taxNumber = () => screen.getByLabelText<HTMLInputElement>("Tax number");
    const svNumber = () => screen.getByLabelText<HTMLInputElement>("Social security number");

    it("shows the saved name, tax number and social security number in the Tax year report group", async () => {
      mocked.getSettings.mockResolvedValue(settings({ reportName: "Alex Example", taxNumber: "12 345/6789", svNumber: "1234 010180" }));
      renderPage();

      expect(screen.getByText("Tax year report")).toBeTruthy();
      await waitFor(() => expect(name().value).toBe("Alex Example"));
      expect(taxNumber().value).toBe("12 345/6789");
      expect(svNumber().value).toBe("1234 010180");
    });

    it("shows empty fields by default", async () => {
      renderPage();

      await screen.findByText("Built-in rules 2026 v1 · open");
      expect(name().value).toBe("");
      expect(taxNumber().value).toBe("");
      expect(svNumber().value).toBe("");
    });

    it("saves a typed name on blur", async () => {
      renderPage();

      await userEvent.type(name(), "Alex Example");
      await userEvent.tab();

      expect(mocked.updateSettings).toHaveBeenCalledWith({ reportName: "Alex Example" });
    });

    it("saves a typed tax number on Return", async () => {
      renderPage();

      await userEvent.type(taxNumber(), "12 345/6789{Enter}");

      expect(mocked.updateSettings).toHaveBeenCalledWith({ taxNumber: "12 345/6789" });
    });

    it("saves a typed social security number on Return", async () => {
      renderPage();

      await userEvent.type(svNumber(), "1234 010180{Enter}");

      expect(mocked.updateSettings).toHaveBeenCalledWith({ svNumber: "1234 010180" });
    });

    it("saves nothing when a field is left unchanged", async () => {
      renderPage();

      await userEvent.click(name());
      await userEvent.tab();

      expect(mocked.updateSettings).not.toHaveBeenCalled();
    });

    it.each([
      ["name", name, "Alex Example"],
      ["tax number", taxNumber, "12 345/6789"],
      ["social security number", svNumber, "1234 010180"],
    ])("keeps the typed %s under Rust's message when it is refused", async (_label, field, text) => {
      mocked.updateSettings.mockRejectedValue({ kind: "invalid_input", message: "That value is not valid", code: null });
      renderPage();

      await userEvent.type(field(), `${text}{Enter}`);

      expect((await screen.findByRole("alert")).textContent).toBe("That value is not valid");
      expect(field().value).toBe(text);
      expect(toasts()).toEqual([]);
    });

    it("brings the saved value back on Escape", async () => {
      mocked.getSettings.mockResolvedValue(settings({ reportName: "Alex Example" }));
      renderPage();
      await waitFor(() => expect(name().value).toBe("Alex Example"));

      await userEvent.type(name(), " Jr");
      await userEvent.keyboard("{Escape}");

      expect(name().value).toBe("Alex Example");
      expect(mocked.updateSettings).not.toHaveBeenCalled();
    });
  });

  describe("import", () => {
    afterEach(() => setLanguage("en"));

    const chooseFile = async () => {
      renderPage();
      await userEvent.click(await screen.findByRole("button", { name: "Import…" }));
    };

    it("shows the Import JSON row below the years", async () => {
      renderPage();

      const lastYear = await screen.findByRole("button", { name: /^2025/ });
      const row = screen.getByText("Import JSON");
      expect(lastYear.compareDocumentPosition(row) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      expect(screen.getByRole("button", { name: "Import…" })).toBeTruthy();
    });

    it("imports nothing and shows no toast when the file panel is cancelled", async () => {
      mocked.rulesImportChoose.mockResolvedValue(null);
      await chooseFile();

      await waitFor(() => expect(mocked.rulesImportChoose).toHaveBeenCalled());
      expect(screen.queryByRole("alertdialog")).toBeNull();
      expect(mocked.rulesImport).not.toHaveBeenCalled();
      expect(toasts()).toEqual([]);
    });

    it.each([
      ["lists the problems of a file that has some", { problems: ["a", "b"] }, "This file can't be imported: a; b"],
      ["reports a file without a year", { year: null, problems: ["year is missing"] }, "This file can't be imported: year is missing"],
    ])("%s as an error toast without asking or importing", async (_name, patch, message) => {
      mocked.rulesImportChoose.mockResolvedValue(found(patch));
      await chooseFile();

      await waitFor(() => expect(toasts()).toEqual([{ kind: "error", message }]));
      expect(screen.queryByRole("alertdialog")).toBeNull();
      expect(mocked.rulesImport).not.toHaveBeenCalled();
    });

    it("says there is nothing to import when the file matches the rules of the year it replaces", async () => {
      mocked.rulesImportChoose.mockResolvedValue(found({ year: 2026, replaces: true, changes: [] }));
      await chooseFile();

      await waitFor(() => expect(toasts()).toEqual([{ kind: "info", message: "The file matches the rules of 2026; nothing to import." }]));
      expect(screen.queryByRole("alertdialog")).toBeNull();
      expect(mocked.rulesImport).not.toHaveBeenCalled();
    });

    it("asks before starting a new year from the file and imports its text once confirmed, with an undo toast", async () => {
      mocked.rulesImportChoose.mockResolvedValue(found({ text: '{"year":2029,"items":[]}' }));
      mocked.rulesImport.mockResolvedValue("Imported the Tax Rules for 2029");
      await chooseFile();

      const confirm = await screen.findByRole("alertdialog", { name: "Import the Tax Rules for 2029?" });
      expect(within(confirm).getByText("Starts tax year 2029 with the rules from the file. You can undo it.")).toBeTruthy();
      expect(mocked.rulesImport).not.toHaveBeenCalled();
      await userEvent.click(within(confirm).getByRole("button", { name: "Import" }));

      await waitFor(() => expect(toasts()).toEqual([{ kind: "success", message: "Imported the Tax Rules for 2029" }]));
      expect(mocked.rulesImport).toHaveBeenCalledWith('{"year":2029,"items":[]}');
      expect(shownToasts()[0].action?.label).toBe("Undo");
    });

    it("lists what changes when the file replaces the rules of a year", async () => {
      mocked.rulesImportChoose.mockResolvedValue(found({ year: 2026, replaces: true, changes: ["X", "Y"] }));
      await chooseFile();

      const confirm = await screen.findByRole("alertdialog", { name: "Import the Tax Rules for 2026?" });
      expect(within(confirm).getByText("Replaces the rules of 2026: X; Y. You can undo it.")).toBeTruthy();
    });

    it("imports nothing when the question is declined", async () => {
      mocked.rulesImportChoose.mockResolvedValue(found());
      await chooseFile();

      await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Cancel" }));

      expect(screen.queryByRole("alertdialog")).toBeNull();
      expect(mocked.rulesImport).not.toHaveBeenCalled();
      expect(toasts()).toEqual([]);
    });

    it("keeps the question open with Rust's message and no toast when importing fails", async () => {
      mocked.rulesImportChoose.mockResolvedValue(found());
      mocked.rulesImport.mockRejectedValue({ kind: "invalid_input", message: "Year 2029 is closed", code: null });
      await chooseFile();

      await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Import" }));

      expect(await within(screen.getByRole("alertdialog")).findByText("Year 2029 is closed")).toBeTruthy();
      expect(toasts()).toEqual([]);
    });

    it("shows an error toast when the file panel fails", async () => {
      mocked.rulesImportChoose.mockRejectedValue({ kind: "io", message: "Can't read the file", code: null });
      await chooseFile();

      await waitFor(() => expect(toasts()).toEqual([{ kind: "error", message: "Can't read the file" }]));
    });

    it("words the row and the confirmation in German", async () => {
      setLanguage("de");
      mocked.rulesImportChoose.mockResolvedValue(found());
      renderPage();

      expect(await screen.findByText("JSON importieren")).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "Importieren …" }));

      const confirm = await screen.findByRole("alertdialog", { name: "Steuerregeln für 2029 importieren?" });
      expect(within(confirm).getByRole("button", { name: "Importieren" })).toBeTruthy();
    });
  });
});
