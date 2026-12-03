import { useLanguage, t } from "../../i18n";
import { de } from "../../i18n/de";
import { en, type Messages } from "../../i18n/en";
import type { SettingsPage, SettingsRow } from "../registry";
import { AboutPage } from "./AboutPage";
import { AccountsPage } from "./AccountsPage";
import { AppearancePage } from "./AppearancePage";
import { PrivacyPage } from "./PrivacyPage";
import { RemindersPage } from "./RemindersPage";
import { RulesPage } from "./RulesPage";
import { RulesYearPage } from "./RulesYearPage";
import { ShortcutsPage } from "./ShortcutsPage";
import { StatusPage } from "./StatusPage";
import { TaxRulesPage } from "./TaxRulesPage";
import { VendorsPage } from "./VendorsPage";

type Settings = Messages["settings"];
type Pick = (s: Settings) => string;

/** The language the window isn't in, so its titles still find a row. */
const other = (): Settings => (useLanguage.getState().language === "de" ? en : de).settings;

/** A row titled in the current language; the search also finds it by its title in the other one. */
function row(id: string, title: Pick, keywords: string[] = []): SettingsRow {
  return {
    id,
    get title() {
      return title(t().settings);
    },
    get keywords() {
      return [...keywords, title(other())];
    },
  };
}

function page(fields: Omit<SettingsPage, "label" | "group" | "intro" | "aliases">, texts: { group: Pick; label: Pick; intro?: Pick }): SettingsPage {
  return {
    ...fields,
    get group() {
      return texts.group(t().settings);
    },
    get label() {
      return texts.label(t().settings);
    },
    get intro() {
      return texts.intro?.(t().settings);
    },
    get aliases() {
      return [texts.label(other()), texts.group(other())];
    },
  };
}

const finance: Pick = (s) => s.window.groups.finance;
const app: Pick = (s) => s.window.groups.app;

/** Every Settings page in nav order (mockup Settings); texts follow the language (ADR 0050). */
export const SETTINGS_PAGES: SettingsPage[] = [
  page(
    {
      id: "rules",
      icon: "rules",
      Body: RulesPage,
      rows: [row("add-rule", (s) => s.rules.newRule, ["ignore", "assign", "item", "bank text", "banktext", "ignorieren"]), row("rerun", (s) => s.rules.rerun, ["re-run", "rerun"])],
    },
    { group: finance, label: (s) => s.rules.label, intro: (s) => s.rules.intro },
  ),
  page(
    {
      id: "vendors",
      icon: "vendors",
      Body: VendorsPage,
      rows: [row("vendor-list", (s) => s.vendors.list, ["rename", "merge", "default item", "umbenennen", "zusammenführen"]), row("vendor-rules", (s) => s.vendors.rules, ["delete", "löschen"])],
    },
    { group: finance, label: (s) => s.vendors.label, intro: (s) => s.vendors.intro },
  ),
  page(
    {
      id: "accounts",
      icon: "accounts",
      Body: AccountsPage,
      rows: [
        row("transactions", (s) => s.accounts.transactionsLabel, ["transaktionen", "kontoauszüge", "abos", "statements", "subscriptions"]),
        row("bank-accounts", (s) => s.accounts.bankAccounts, ["iban", "bank"]),
        row("own-transfers", (s) => s.accounts.ownTransfers, ["transfer", "umbuchung"]),
        row("add-account", (s) => s.accounts.add, ["new", "bank", "neu"]),
      ],
    },
    { group: finance, label: (s) => s.accounts.label },
  ),
  page(
    {
      id: "taxrules",
      icon: "taxRules",
      Body: TaxRulesPage,
      detail: { title: (year) => t().settings.taxRules.yearTitle(year), Body: RulesYearPage },
      rows: [
        row("tax-years", (s) => s.taxRules.years, ["rules", "regeln", "kilometergeld", "kennzahl", "json", "pauschale", "gwg"]),
        row("start-year", (s) => s.taxRules.startButton.replace("…", "").trim(), ["next year", "new year", "nächstes jahr", "neues jahr"]),
        row("import-rules", (s) => s.taxRules.importTitle, ["json", "file", "datei", "import"]),
        row("questions", (s) => s.taxRules.homeOffice, ["homeoffice", "home office", "telearbeit", "telework", "angaben", "questions"]),
        row("report-identity", (s) => s.taxRules.report, ["name", "steuernummer", "tax number", "sv-nummer", "sozialversicherung", "social security", "export", "pdf", "deckblatt", "cover"]),
      ],
    },
    { group: finance, label: (s) => s.taxRules.label, intro: (s) => s.taxRules.intro },
  ),
  page(
    {
      id: "reminders",
      icon: "reminders",
      Body: RemindersPage,
      rows: [
        row("notifications", (s) => s.reminders.notifications, ["persistent", "alert", "banner", "system settings", "dauerhaft", "mitteilungen", "systemeinstellungen"]),
        row("default-reminder", (s) => s.reminders.defaultReminder, ["renewal", "notification", "mitteilung"]),
        row("price-changes", (s) => s.reminders.priceChanges, ["plan", "notification", "preis"]),
        row("import-after", (s) => s.reminders.importAfter, ["statement", "overdue", "kontoauszug"]),
        row("gaps", (s) => s.reminders.gaps, ["statement", "missing", "lücke"]),
        row("month", (s) => s.reminders.month, ["monthly", "previous month", "monat", "vormonat"]),
        row("filing", (s) => s.reminders.filing, ["tax year", "march", "close", "steuerjahr", "märz"]),
        row("year-end", (s) => s.reminders.yearEnd, ["december", "dezember", "year end", "jahresende"]),
      ],
    },
    { group: app, label: (s) => s.reminders.label, intro: (s) => s.reminders.intro },
  ),
  page(
    {
      id: "privacy",
      icon: "privacy",
      Body: PrivacyPage,
      rows: [
        row("data-folder", (s) => s.privacy.dataFolder, ["location", "finder", "ort"]),
        row("verify-files", (s) => s.privacy.verify, ["checksum", "integrity", "missing", "prüfsumme"]),
        row("archive", (s) => s.privacy.archiveDays, ["delete", "exclude", "archive", "löschen"]),
        row("deletion-log", (s) => s.privacy.deletionLog, ["deleted", "delete", "gelöscht"]),
        row("backup", (s) => s.privacy.timeMachine, ["backup"]),
        row("network", (s) => s.privacy.internet, ["network", "offline", "netzwerk"]),
      ],
    },
    { group: app, label: (s) => s.privacy.label, intro: (s) => s.privacy.intro },
  ),
  page(
    {
      id: "appearance",
      icon: "appearance",
      Body: AppearancePage,
      rows: [
        row("language", (s) => s.appearance.language, ["sprache", "deutsch", "german", "english", "englisch"]),
        row("mode", (s) => s.appearance.mode, ["dark", "light", "automatic", "theme", "dunkel", "hell"]),
        row("accent", (s) => s.appearance.accent, ["color", "farbe"]),
        row("original-currency", (s) => s.appearance.originalCurrency, ["usd", "currency", "währung"]),
      ],
    },
    { group: app, label: (s) => s.appearance.label },
  ),
  page(
    {
      id: "shortcuts",
      icon: "shortcuts",
      Body: ShortcutsPage,
      rows: [
        row("commands", (s) => s.shortcuts.everyWindow, ["commands", "keys", "rebind", "keyboard", "reassign", "befehle", "tasten"]),
        row("page-keys", (s) => s.shortcuts.everyPage, ["esc", "rows", "step", "arrows", "zeilen", "pfeile"]),
        row("review-keys", (s) => s.shortcuts.reviewPage, ["review keys", "anv", "skip"]),
      ],
    },
    { group: app, label: (s) => s.shortcuts.label, intro: (s) => s.shortcuts.intro },
  ),
  page(
    {
      id: "status",
      icon: "status",
      Body: StatusPage,
      rows: [
        row("status-statements", (s) => s.status.statements, ["balance", "gap", "saldo", "lücke"]),
        row("status-files", (s) => s.status.files, ["checksum", "journal", "inbox"]),
        row("status-rules", (s) => s.status.rulesFiles, ["json", "unverified", "ungeprüft"]),
      ],
    },
    { group: app, label: (s) => s.status.label, intro: (s) => s.status.intro },
  ),
  page(
    {
      id: "about",
      icon: "about",
      Body: AboutPage,
      rows: [
        row("version", (s) => s.about.version),
        row("about-data-folder", (s) => s.about.dataFolder, ["finder", "show"]),
        row("about-log-folder", (s) => s.about.logFolder, ["logs", "diagnostics"]),
      ],
    },
    { group: app, label: (s) => s.about.label },
  ),
];
