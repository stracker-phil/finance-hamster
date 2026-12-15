import { searchSettings } from "@burrow/ui";
import { describe, expect, it } from "vitest";
import { setLanguage } from "../../i18n";
import { SETTINGS_PAGES } from "./index";

const found = (query: string) => searchSettings(SETTINGS_PAGES, query).map((m) => (m.row ? `${m.page.id}/${m.row.id}` : m.page.id));
const titled = (group: string) => SETTINGS_PAGES.filter((p) => p.group === group).map((p) => p.title);

describe("SETTINGS_PAGES", () => {
  it("puts Rules, Vendors, Accounts and Tax Rules in the Finance group ahead of the App pages", () => {
    expect(SETTINGS_PAGES.slice(0, 4).map((p) => p.group)).toEqual(["Finance", "Finance", "Finance", "Finance"]);
    expect(titled("Finance")).toEqual(["Rules", "Vendors", "Accounts", "Tax Rules"]);
    expect(titled("App")).toEqual(["Reminders", "Privacy & Data", "Appearance", "Shortcuts", "Status", "About"]);
  });

  it("titles pages and rows in the current language", () => {
    setLanguage("de");

    expect(SETTINGS_PAGES.map((p) => p.group)).toContain("Finanzen");
    expect(SETTINGS_PAGES.find((p) => p.id === "appearance")?.title).toBe("Darstellung");
  });

  describe("in German", () => {
    it.each([
      ["Appearance", "appearance"],
      ["Privacy & Data", "privacy"],
      ["Finance", "rules"],
    ])("still finds a page by its English title or group %s", (query, id) => {
      setLanguage("de");

      expect(found(query)).toContain(id);
    });

    it("still finds a row by its English title", () => {
      setLanguage("de");

      expect(found("Verify files")).toContain("privacy/verify-files");
    });
  });

  it("finds the About version row", () => {
    expect(found("Version")).toContain("about/about-version");
  });

  it.each([
    ["New rule", "rules/add-rule"],
    ["Apply rules again", "rules/rerun"],
    ["bank text", "rules/add-rule"],
    ["rerun", "rules/rerun"],
  ])("finds the Rules row for %s", (query, hit) => {
    expect(found(query)).toContain(hit);
  });

  it.each([
    ["Tax years", "taxrules/tax-years"],
    ["Kennzahl", "taxrules/tax-years"],
    ["JSON", "taxrules/tax-years"],
    ["IBAN", "accounts/bank-accounts"],
    ["Hide transfers", "accounts/own-transfers"],
    ["Start next year", "taxrules/start-year"],
    ["Steuerjahre", "taxrules/tax-years"],
    ["Tax year report", "taxrules/report-identity"],
    ["Steuernummer", "taxrules/report-identity"],
    ["cover", "taxrules/report-identity"],
    ["SV-Nummer", "taxrules/report-identity"],
    ["Sozialversicherung", "taxrules/report-identity"],
    ["social security", "taxrules/report-identity"],
    ["merge", "vendors/vendor-list"],
    ["default item", "vendors/vendor-list"],
    ["Days in Archive", "privacy/archive"],
    ["exclude", "privacy/archive"],
    ["Deletion log", "privacy/deletion-log"],
    ["Verify files", "privacy/verify-files"],
    ["checksum", "privacy/verify-files"],
    ["Time Machine", "privacy/backup"],
    ["backup", "privacy/backup"],
    ["rebind", "shortcuts/commands"],
    ["keyboard", "shortcuts/commands"],
    ["In every window", "shortcuts/commands"],
    ["On the Review page", "shortcuts/review-keys"],
    ["Review keys", "shortcuts/review-keys"],
    ["skip", "shortcuts/review-keys"],
    ["Data folder", "about/about-data-folder"],
    ["finder", "about/about-data-folder"],
    ["Log folder", "about/about-log-folder"],
    ["diagnostics", "about/about-log-folder"],
    ["Statement chains", "status/status-statements"],
    ["Files and journal", "status/status-files"],
    ["Rules files", "status/status-rules"],
  ])("finds the row for %s", (query, hit) => {
    expect(found(query)).toContain(hit);
  });

  it.each([
    ["Notifications", "reminders/notifications"],
    ["persistent", "reminders/notifications"],
    ["dauerhaft", "reminders/notifications"],
    ["mitteilungen", "reminders/notifications"],
    ["Default reminder", "reminders/default-reminder"],
    ["renewal", "reminders/default-reminder"],
    ["price changes", "reminders/price-changes"],
    ["Remind me to import", "reminders/import-after"],
    ["overdue", "reminders/import-after"],
    ["gaps", "reminders/gaps"],
    ["Finish the previous month", "reminders/month"],
    ["monthly", "reminders/month"],
    ["Vormonat", "reminders/month"],
    ["monat", "reminders/month"],
    ["Filing reminder", "reminders/filing"],
    ["Before the year ends", "reminders/year-end"],
    ["december", "reminders/year-end"],
    ["Jahresende", "reminders/year-end"],
  ])("finds the Reminders row for %s", (query, hit) => {
    expect(found(query)).toContain(hit);
  });

  it.each([
    ["Record usage", "privacy/record-usage"],
    ["Show Usage Log", "privacy/usage-log"],
    ["usage", "privacy/record-usage"],
    ["log", "privacy/usage-log"],
    ["nutzung", "privacy/record-usage"],
    ["protokoll", "privacy/usage-log"],
  ])("finds the usage log row for %s", (query, hit) => {
    expect(found(query)).toContain(hit);
  });

  it.each(["homeoffice", "home office", "telearbeit", "telework", "angaben", "questions"])("finds the Tax Rules questions row for %s", (query) => {
    expect(found(query)).toContain("taxrules/questions");
  });

  it("finds no year check row any more", () => {
    expect(found("year check").filter((hit) => hit.includes("year-check"))).toEqual([]);
  });

  it.each(["Bank statements and subscriptions", "transaktionen", "kontoauszüge", "abos", "statements", "subscriptions"])("finds the Accounts transactions row for %s", (query) => {
    expect(found(query)).toContain("accounts/transactions");
  });

  it.each(["sprache", "deutsch", "german", "englisch"])("finds the Appearance language row for %s", (query) => {
    expect(found(query)).toContain("appearance/language");
  });

  it("finds the Finance pages by their group name", () => {
    expect(found("finance")).toEqual(expect.arrayContaining(["rules", "vendors", "accounts", "taxrules"]));
  });
});
