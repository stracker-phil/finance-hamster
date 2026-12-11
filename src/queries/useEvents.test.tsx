import { act, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { HOME } from "../state/route";
import { useStore } from "../state/store";
import { account } from "../test/accounts";
import { events } from "../test/apiMock";
import { renderWithQuery } from "../test/renderWithQuery";
import { accountStatements, archivedDocument, deletionView, documentGroup, estimate, documentRow, documentView, historyEntry, lineChoice, openDocument, otherGroup, otherListRow, otherView, statementListRow, statementView, vendorView, vendorsView } from "../test/documents";
import { fileProblem, lastFileCheck, statusGroup } from "../test/integrity";
import { payslipView, payslipsYear } from "../test/payslips";
import { ruleForm, ruleView, rulesView } from "../test/lineRules";
import { reviewLine, reviewQueue } from "../test/review";
import { accountCoverage, accountLines, coverage, lineView, statementGroup } from "../test/statements";
import { matchCount, subscriptionDetail, subscriptionForm, subscriptionsOverview, subscriptionsView } from "../test/subscriptions";
import { step, todayView } from "../test/today";
import { categoryChoice, elsewhere, yearPage } from "../test/year";
import { useAccounts } from "./accounts";
import { useBackupIncluded } from "./app";
import { useCommands } from "./commands";
import { useArchive, useDeletions, useDocument, useDocumentEstimate, useDocumentHistory, useDocumentLineOptions, useDocuments, useOpenDocuments, useVendors, useYearLog } from "./documents";
import { useLastFileCheck, useStatus } from "./integrity";
import { useLineRules, useRulePreview } from "./lineRules";
import { usePayslip, usePayslipsYear } from "./payslips";
import { useNotificationPermission } from "./notifications";
import { useProfiles } from "./profiles";
import { useReviewQueue } from "./review";
import { useOther, useOthers } from "./others";
import { useAccountLines, useCoverage, useStatement, useStatementsList } from "./statements";
import { useMatchCount, useSubscription, useSubscriptions } from "./subscriptions";
import { useTaxYears } from "./taxYears";
import { useToday } from "./today";
import { useElsewhere, useYearCategories, useYearNotes, useYearPage } from "./year";
import { useEvents } from "./useEvents";

const mocked = vi.mocked(api, true);

function Probe() {
  useEvents();
  const { data: accounts } = useAccounts();
  const { data: years } = useTaxYears();
  return (
    <>
      <p>Accounts: {accounts?.map((a) => a.name).join(", ")}</p>
      <p>Years: {years?.map((y) => y.year).join(", ")}</p>
    </>
  );
}

async function emitDataChanged(tables: string[]) {
  await waitFor(() => expect(events.listening("data_changed")).toBeGreaterThan(0));
  await act(async () => events.emit("data_changed", { tables }));
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.listen.mockImplementation(events.listen);
  mocked.listAccounts.mockResolvedValue([account({ name: "Private" })]);
  mocked.listTaxYears.mockResolvedValue([{ year: 2026, state: "open", ruleset: "2026 v1" }]);
});

describe("useEvents", () => {
  it("refetches the accounts when data_changed names the accounts table", async () => {
    renderWithQuery(<Probe />);
    await screen.findByText("Accounts: Private");
    mocked.listAccounts.mockResolvedValue([account({ name: "Private" }), account({ id: "acc-2", name: "Savings" })]);

    await emitDataChanged(["accounts"]);

    expect(await screen.findByText("Accounts: Private, Savings")).toBeTruthy();
    expect(screen.getByText("Years: 2026")).toBeTruthy();
  });

  it("refetches the tax years when data_changed names the tax_years table", async () => {
    renderWithQuery(<Probe />);
    await screen.findByText("Years: 2026");
    mocked.listTaxYears.mockResolvedValue([
      { year: 2027, state: "open", ruleset: "2027 v1" },
      { year: 2026, state: "closed", ruleset: "2026 v1" },
    ]);

    await emitDataChanged(["tax_years"]);

    expect(await screen.findByText("Years: 2027, 2026")).toBeTruthy();
    expect(screen.getByText("Accounts: Private")).toBeTruthy();
  });

  describe("statement tables", () => {
    function StatementsProbe() {
      useEvents();
      const { data: coverage } = useCoverage();
      const { data: lines } = useAccountLines("acc-1");
      return (
        <>
          <p>Coverage: {coverage?.accounts.map((a) => a.last).join(", ")}</p>
          <p>Lines: {lines?.groups.map((g) => g.label).join(", ")}</p>
        </>
      );
    }

    const loaded = async () => {
      renderWithQuery(<StatementsProbe />);
      await screen.findByText("Coverage: Nr. 009 · until 31 Oct");
      await screen.findByText("Lines: Nr. 009/2026");
    };

    const newer = () => {
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ last: "Nr. 010 · until 10 Nov" })] }));
      mocked.accountLines.mockResolvedValue(accountLines({ groups: [statementGroup({ label: "Nr. 010/2026" }), statementGroup({ id: "st-0", label: "Nr. 009/2026" })] }));
    };

    beforeEach(() => {
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ last: "Nr. 009 · until 31 Oct" })] }));
      mocked.accountLines.mockResolvedValue(accountLines({ groups: [statementGroup({ label: "Nr. 009/2026" })] }));
    });

    it.each(["statements", "accounts"])("refetches the coverage and the account lines when data_changed names the %s table", async (table) => {
      await loaded();
      newer();

      await emitDataChanged([table]);

      expect(await screen.findByText("Coverage: Nr. 010 · until 10 Nov")).toBeTruthy();
      expect(await screen.findByText("Lines: Nr. 010/2026, Nr. 009/2026")).toBeTruthy();
    });

    it.each(["document_links", "vendors"])("refetches the account lines but keeps the coverage when data_changed names the %s table", async (table) => {
      await loaded();
      newer();

      await emitDataChanged([table]);

      expect(await screen.findByText("Lines: Nr. 010/2026, Nr. 009/2026")).toBeTruthy();
      expect(screen.getByText("Coverage: Nr. 009 · until 31 Oct")).toBeTruthy();
    });

    it("refetches the coverage and the account lines when data_changed names the documents table", async () => {
      await loaded();
      newer();

      await emitDataChanged(["documents"]);

      expect(await screen.findByText("Lines: Nr. 010/2026, Nr. 009/2026")).toBeTruthy();
      expect(await screen.findByText("Coverage: Nr. 010 · until 10 Nov")).toBeTruthy();
    });

    it("refetches the coverage and the account lines when data_changed names the transactions table", async () => {
      await loaded();
      newer();

      await emitDataChanged(["transactions"]);

      expect(await screen.findByText("Lines: Nr. 010/2026, Nr. 009/2026")).toBeTruthy();
      expect(await screen.findByText("Coverage: Nr. 010 · until 10 Nov")).toBeTruthy();
    });
  });

  describe("statements and other documents as documents", () => {
    function DocumentKindsProbe() {
      useEvents();
      const { data: list } = useStatementsList("");
      const { data: statement } = useStatement("st-10");
      const { data: groups } = useOthers("");
      const { data: other } = useOther("other-1");
      return (
        <>
          <p>Statements: {list?.flatMap((a) => a.statements.map((s) => s.title)).join(", ")}</p>
          <p>Statement: {statement?.title}</p>
          <p>Others: {groups?.flatMap((g) => g.documents.map((d) => d.title)).join(", ")}</p>
          <p>Other: {other?.title}</p>
        </>
      );
    }

    const shown = {
      statements: ["Statements: Nr. 009/2026", "Statements: Nr. 010/2026"],
      statement: ["Statement: Private · Nr. 009/2026", "Statement: Private · Nr. 010/2026"],
      others: ["Others: Old Lease", "Others: New Lease"],
      other: ["Other: Old Lease", "Other: New Lease"],
    } as const;

    beforeEach(() => {
      mocked.statementsList.mockResolvedValue([accountStatements({ statements: [statementListRow({ title: "Nr. 009/2026" })] })]);
      mocked.statementView.mockResolvedValue(statementView({ title: "Private · Nr. 009/2026" }));
      mocked.othersList.mockResolvedValue([otherGroup({ documents: [otherListRow({ title: "Old Lease" })] })]);
      mocked.otherView.mockResolvedValue(otherView({ title: "Old Lease" }));
    });

    it.each([
      ["statements", ["statements", "statement"]],
      ["accounts", ["statements", "statement"]],
      ["transactions", ["statements", "statement"]],
      ["others", ["others", "other"]],
      ["documents", []],
    ] as const)("when data_changed names the %s table, refetches %j and keeps the rest", async (table, refreshed) => {
      renderWithQuery(<DocumentKindsProbe />);
      for (const [old] of Object.values(shown)) await screen.findByText(old);
      mocked.statementsList.mockResolvedValue([accountStatements({ statements: [statementListRow({ title: "Nr. 010/2026" })] })]);
      mocked.statementView.mockResolvedValue(statementView({ title: "Private · Nr. 010/2026" }));
      mocked.othersList.mockResolvedValue([otherGroup({ documents: [otherListRow({ title: "New Lease" })] })]);
      mocked.otherView.mockResolvedValue(otherView({ title: "New Lease" }));

      await emitDataChanged([table]);

      for (const key of refreshed) expect(await screen.findByText(shown[key][1])).toBeTruthy();
      for (const key of Object.keys(shown) as (keyof typeof shown)[]) {
        if (!(refreshed as readonly string[]).includes(key)) expect(screen.getByText(shown[key][0])).toBeTruthy();
      }
    });
  });

  describe("review", () => {
    function ReviewProbe() {
      useEvents();
      const { data } = useReviewQueue();
      return <p>Review: {data?.lines.map((l) => l.title).join(", ")}</p>;
    }

    it.each(["decisions", "transactions", "accounts", "tax_years"])("refetches the review queue when data_changed names the %s table", async (table) => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue());
      renderWithQuery(<ReviewProbe />);
      await screen.findByText("Review: Example Bookshop");
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [reviewLine({ title: "Example Cinema" })] }));

      await emitDataChanged([table]);

      expect(await screen.findByText("Review: Example Cinema")).toBeTruthy();
    });

    it("keeps the review queue when data_changed names an unrelated table", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue());
      renderWithQuery(<ReviewProbe />);
      await screen.findByText("Review: Example Bookshop");
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [] }));

      await emitDataChanged(["documents"]);

      expect(screen.getByText("Review: Example Bookshop")).toBeTruthy();
    });

    it("refetches the coverage and the account lines when data_changed names the decisions table", async () => {
      function DecisionsProbe() {
        useEvents();
        const { data: cov } = useCoverage();
        const { data: lines } = useAccountLines("acc-1");
        return (
          <>
            <p>Coverage: {cov?.accounts.map((a) => a.toReview).join(", ")}</p>
            <p>Lines: {lines?.groups.flatMap((g) => g.lines.map((l) => l.status)).join(", ")}</p>
          </>
        );
      }
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ toReview: 1 })] }));
      mocked.accountLines.mockResolvedValue(accountLines({ groups: [statementGroup({ lines: [lineView({ status: "review" })] })] }));
      renderWithQuery(<DecisionsProbe />);
      await screen.findByText("Coverage: 1");
      await screen.findByText("Lines: review");
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ toReview: 0 })] }));
      mocked.accountLines.mockResolvedValue(accountLines({ groups: [statementGroup({ lines: [lineView({ status: "anv" })] })] }));

      await emitDataChanged(["decisions"]);

      expect(await screen.findByText("Coverage: 0")).toBeTruthy();
      expect(await screen.findByText("Lines: anv")).toBeTruthy();
    });
  });

  describe("line rules", () => {
    function RulesProbe() {
      useEvents();
      const { data } = useLineRules();
      return <p>Rules: {data?.groups.flatMap((g) => g.rules.map((r) => r.label)).join(", ")}</p>;
    }

    it.each(["rules", "decisions", "transactions", "accounts", "tax_years"])("refetches the line rules when data_changed names the %s table", async (table) => {
      mocked.rulesView.mockResolvedValue(rulesView());
      renderWithQuery(<RulesProbe />);
      await screen.findByText("Rules: Bank text contains ALPENMARKT");
      mocked.rulesView.mockResolvedValue(rulesView({ groups: [{ title: "Ignore", rules: [ruleView({ label: "Bank text contains BILLA" })] }] }));

      await emitDataChanged([table]);

      expect(await screen.findByText("Rules: Bank text contains BILLA")).toBeTruthy();
    });

    it("keeps the line rules when data_changed names an unrelated table", async () => {
      mocked.rulesView.mockResolvedValue(rulesView());
      renderWithQuery(<RulesProbe />);
      await screen.findByText("Rules: Bank text contains ALPENMARKT");
      mocked.rulesView.mockResolvedValue(rulesView({ groups: [] }));

      await emitDataChanged(["documents"]);

      expect(screen.getByText("Rules: Bank text contains ALPENMARKT")).toBeTruthy();
    });

    describe("rule preview", () => {
      function PreviewProbe() {
        useEvents();
        const { data } = useRulePreview(ruleForm());
        return <p>Preview: {data?.text}</p>;
      }

      const preview = (text: string) => mocked.rulePreview.mockResolvedValue({ count: 1, text, examples: [] });

      it.each(["transactions", "decisions", "rules"])("refetches the preview when data_changed names the %s table", async (table) => {
        preview("Old matches");
        renderWithQuery(<PreviewProbe />);
        await screen.findByText("Preview: Old matches");
        preview("New matches");

        await emitDataChanged([table]);

        expect(await screen.findByText("Preview: New matches")).toBeTruthy();
      });

      it("keeps the preview when data_changed names an unrelated table", async () => {
        preview("Old matches");
        renderWithQuery(<PreviewProbe />);
        await screen.findByText("Preview: Old matches");
        preview("New matches");

        await emitDataChanged(["documents"]);

        expect(screen.getByText("Preview: Old matches")).toBeTruthy();
      });
    });
  });

  describe("documents", () => {
    function DocumentsProbe() {
      useEvents();
      const { data: doc } = useDocument("doc-1");
      const { data: groups } = useDocuments("");
      const { data: vendors } = useVendors();
      const { data: options } = useDocumentLineOptions("doc-1", "", true);
      return (
        <>
          <p>Document: {doc?.title}</p>
          <p>List: {groups?.flatMap((g) => g.documents.map((d) => d.title)).join(", ")}</p>
          <p>Vendors: {vendors?.vendors.map((v) => v.name).join(", ")}</p>
          <p>Options: {options?.map((o) => o.title).join(", ")}</p>
        </>
      );
    }

    const shown = {
      document: ["Document: Old Invoice", "Document: New Invoice"],
      list: ["List: Old Invoice", "List: New Invoice"],
      vendors: ["Vendors: Old Vendor", "Vendors: New Vendor"],
      options: ["Options: Old Line", "Options: New Line"],
    } as const;

    beforeEach(() => {
      mocked.documentView.mockResolvedValue(documentView({ title: "Old Invoice" }));
      mocked.documentsList.mockResolvedValue([documentGroup({ documents: [documentRow({ title: "Old Invoice" })] })]);
      mocked.vendorsView.mockResolvedValue(vendorsView({ vendors: [vendorView({ name: "Old Vendor" })] }));
      mocked.documentLineOptions.mockResolvedValue([lineChoice({ title: "Old Line" })]);
    });

    it.each([
      ["documents", ["document", "list", "vendors", "options"]],
      ["vendors", ["document", "list", "vendors"]],
      ["document_links", ["document", "list", "options"]],
      ["tax_years", ["document", "list", "vendors"]],
      ["accounts", ["document", "options"]],
      ["transactions", ["options"]],
    ] as const)("when data_changed names the %s table, refetches %j and keeps the rest", async (table, refreshed) => {
      renderWithQuery(<DocumentsProbe />);
      for (const [old] of Object.values(shown)) await screen.findByText(old);
      mocked.documentView.mockResolvedValue(documentView({ title: "New Invoice" }));
      mocked.documentsList.mockResolvedValue([documentGroup({ documents: [documentRow({ title: "New Invoice" })] })]);
      mocked.vendorsView.mockResolvedValue(vendorsView({ vendors: [vendorView({ name: "New Vendor" })] }));
      mocked.documentLineOptions.mockResolvedValue([lineChoice({ title: "New Line" })]);

      await emitDataChanged([table]);

      for (const key of refreshed) expect(await screen.findByText(shown[key][1])).toBeTruthy();
      for (const key of Object.keys(shown) as (keyof typeof shown)[]) {
        if (!(refreshed as readonly string[]).includes(key)) expect(screen.getByText(shown[key][0])).toBeTruthy();
      }
    });
  });

  describe("open documents", () => {
    function OpenDocumentsProbe() {
      useEvents();
      const { data } = useOpenDocuments(2026);
      return <p>Open: {data?.map((d) => d.title).join(", ")}</p>;
    }

    it.each(["documents", "vendors", "document_links", "deletions"])("refetches the open documents when data_changed names the %s table", async (table) => {
      mocked.documentsOpen.mockResolvedValue([openDocument({ title: "Old Draft" })]);
      renderWithQuery(<OpenDocumentsProbe />);
      await screen.findByText("Open: Old Draft");
      mocked.documentsOpen.mockResolvedValue([openDocument({ title: "New Draft" })]);

      await emitDataChanged([table]);

      expect(await screen.findByText("Open: New Draft")).toBeTruthy();
    });

    it("keeps the open documents when data_changed names an unrelated table", async () => {
      mocked.documentsOpen.mockResolvedValue([openDocument({ title: "Old Draft" })]);
      renderWithQuery(<OpenDocumentsProbe />);
      await screen.findByText("Open: Old Draft");
      mocked.documentsOpen.mockResolvedValue([openDocument({ title: "New Draft" })]);

      await emitDataChanged(["accounts"]);

      expect(screen.getByText("Open: Old Draft")).toBeTruthy();
    });
  });

  describe("document estimate", () => {
    function EstimateProbe() {
      useEvents();
      const { data } = useDocumentEstimate("line-1", "kz-169");
      return <p>Estimate: {data?.anv}</p>;
    }

    it.each([["tax_years", true], ["documents", false]] as const)("when data_changed names the %s table, refetches the estimate: %s", async (table, refreshed) => {
      mocked.documentEstimate.mockResolvedValue(estimate({ anv: "€72.74" }));
      renderWithQuery(<EstimateProbe />);
      await screen.findByText("Estimate: €72.74");
      mocked.documentEstimate.mockResolvedValue(estimate({ anv: "€80.00" }));

      await emitDataChanged([table]);

      if (refreshed) expect(await screen.findByText("Estimate: €80.00")).toBeTruthy();
      else expect(screen.getByText("Estimate: €72.74")).toBeTruthy();
    });
  });

  describe("history, log and archive", () => {
    function LifecycleProbe() {
      useEvents();
      const { data: history } = useDocumentHistory("doc-1");
      const { data: log } = useYearLog(2026);
      const { data: archive } = useArchive(2026);
      const { data: deletions } = useDeletions();
      return (
        <>
          <p>History: {history?.map((h) => h.text).join(", ")}</p>
          <p>Log: {log?.map((h) => h.text).join(", ")}</p>
          <p>Archive: {archive?.map((a) => a.title).join(", ")}</p>
          <p>Deletions: {deletions?.map((d) => d.title).join(", ")}</p>
        </>
      );
    }

    const shown = {
      history: ["History: Old entry", "History: New entry"],
      log: ["Log: Old entry", "Log: New entry"],
      archive: ["Archive: Old Archived", "Archive: New Archived"],
      deletions: ["Deletions: Old Deleted", "Deletions: New Deleted"],
    } as const;

    beforeEach(() => {
      mocked.documentHistory.mockResolvedValue([historyEntry({ text: "Old entry" })]);
      mocked.yearLog.mockResolvedValue([historyEntry({ text: "Old entry" })]);
      mocked.archiveList.mockResolvedValue([archivedDocument({ title: "Old Archived" })]);
      mocked.deletionLog.mockResolvedValue([deletionView({ title: "Old Deleted" })]);
    });

    it.each([
      ["documents", ["history", "log", "archive"]],
      ["vendors", ["history", "log"]],
      ["document_links", ["history", "log"]],
      ["deletions", ["deletions", "log", "archive"]],
      ["tax_years", ["history", "log"]],
      ["accounts", []],
    ] as const)("when data_changed names the %s table, refetches %j and keeps the rest", async (table, refreshed) => {
      renderWithQuery(<LifecycleProbe />);
      for (const [old] of Object.values(shown)) await screen.findByText(old);
      mocked.documentHistory.mockResolvedValue([historyEntry({ text: "New entry" })]);
      mocked.yearLog.mockResolvedValue([historyEntry({ text: "New entry" })]);
      mocked.archiveList.mockResolvedValue([archivedDocument({ title: "New Archived" })]);
      mocked.deletionLog.mockResolvedValue([deletionView({ title: "New Deleted" })]);

      await emitDataChanged([table]);

      for (const key of refreshed) expect(await screen.findByText(shown[key][1])).toBeTruthy();
      for (const key of Object.keys(shown) as (keyof typeof shown)[]) {
        if (!(refreshed as readonly string[]).includes(key)) expect(screen.getByText(shown[key][0])).toBeTruthy();
      }
    });
  });

  describe("year page and matches elsewhere", () => {
    function YearProbe() {
      useEvents();
      const { data: page } = useYearPage(2026, "");
      const { data: matches } = useElsewhere("pixel");
      return (
        <>
          <p>Year: {page?.total}</p>
          <p>Elsewhere: {matches?.map((m) => m.label).join(", ")}</p>
        </>
      );
    }

    const shown = {
      year: ["Year: €100.00", "Year: €200.00"],
      elsewhere: ["Elsewhere: Old match", "Elsewhere: New match"],
    } as const;

    beforeEach(() => {
      mocked.yearPage.mockResolvedValue(yearPage({ total: "€100.00" }));
      mocked.searchElsewhere.mockResolvedValue([elsewhere({ label: "Old match" })]);
    });

    it.each([
      ["answers", ["year"]],
      ["entries", ["year"]],
      ["documents", ["year", "elsewhere"]],
      ["vendors", ["year", "elsewhere"]],
      ["document_links", ["year", "elsewhere"]],
      ["decisions", ["year", "elsewhere"]],
      ["transactions", ["year", "elsewhere"]],
      ["deletions", ["year", "elsewhere"]],
      ["tax_years", ["year", "elsewhere"]],
      ["payslips", ["year", "elsewhere"]],
      ["accounts", ["elsewhere"]],
      ["statements", ["elsewhere"]],
      ["others", ["elsewhere"]],
      ["rules", []],
    ] as const)("when data_changed names the %s table, refetches %j and keeps the rest", async (table, refreshed) => {
      renderWithQuery(<YearProbe />);
      for (const [old] of Object.values(shown)) await screen.findByText(old);
      mocked.yearPage.mockResolvedValue(yearPage({ total: "€200.00" }));
      mocked.searchElsewhere.mockResolvedValue([elsewhere({ label: "New match" })]);

      await emitDataChanged([table]);

      for (const key of refreshed) expect(await screen.findByText(shown[key][1])).toBeTruthy();
      for (const key of Object.keys(shown) as (keyof typeof shown)[]) {
        if (!(refreshed as readonly string[]).includes(key)) expect(screen.getByText(shown[key][0])).toBeTruthy();
      }
    });
  });

  describe("year notes", () => {
    function NotesProbe() {
      useEvents();
      const { data } = useYearNotes(2026);
      return <p>Notes: {data?.text}</p>;
    }

    beforeEach(() => {
      mocked.yearNotes.mockResolvedValue({ text: "Old note", closed: false, archived: false });
    });

    it.each(["year_notes", "snapshots", "tax_years"])("refetches the notes when data_changed names the %s table", async (table) => {
      renderWithQuery(<NotesProbe />);
      await screen.findByText("Notes: Old note");
      mocked.yearNotes.mockResolvedValue({ text: "New note", closed: false, archived: false });

      await emitDataChanged([table]);

      expect(await screen.findByText("Notes: New note")).toBeTruthy();
    });

    it("keeps the notes when data_changed names an unrelated table", async () => {
      renderWithQuery(<NotesProbe />);
      await screen.findByText("Notes: Old note");
      mocked.yearNotes.mockResolvedValue({ text: "New note", closed: false, archived: false });

      await emitDataChanged(["accounts"]);

      expect(screen.getByText("Notes: Old note")).toBeTruthy();
    });
  });

  describe("payslips", () => {
    function PayslipsProbe() {
      useEvents();
      const { data: panel } = usePayslipsYear(2026);
      const { data: payslip } = usePayslip("ps-7");
      const { data: page } = useYearPage(2026, "");
      return (
        <>
          <p>Panel: {panel?.homeOfficeDays}</p>
          <p>Payslip: {payslip?.title}</p>
          <p>Year: {page?.total}</p>
        </>
      );
    }

    const shown = {
      panel: ["Panel: Old days", "Panel: New days"],
      payslip: ["Payslip: Old title", "Payslip: New title"],
      year: ["Year: €100.00", "Year: €200.00"],
    } as const;

    beforeEach(() => {
      mocked.payslipsYear.mockResolvedValue(payslipsYear({ homeOfficeDays: "Old days" }));
      mocked.payslipView.mockResolvedValue(payslipView({ title: "Old title" }));
      mocked.yearPage.mockResolvedValue(yearPage({ total: "€100.00" }));
    });

    it.each([
      ["payslips", ["panel", "payslip", "year"]],
      ["tax_years", ["panel", "payslip", "year"]],
      ["accounts", ["panel", "payslip"]],
      ["statements", ["panel", "payslip"]],
      ["transactions", ["panel", "payslip", "year"]],
      ["documents", []],
    ] as const)("when data_changed names the %s table, refetches %j and keeps the rest", async (table, refreshed) => {
      renderWithQuery(<PayslipsProbe />);
      for (const [old] of Object.values(shown)) await screen.findByText(old);
      mocked.payslipsYear.mockResolvedValue(payslipsYear({ homeOfficeDays: "New days" }));
      mocked.payslipView.mockResolvedValue(payslipView({ title: "New title" }));
      mocked.yearPage.mockResolvedValue(yearPage({ total: "€200.00" }));

      await emitDataChanged([table]);

      for (const key of refreshed) expect(await screen.findByText(shown[key][1])).toBeTruthy();
      for (const key of Object.keys(shown) as (keyof typeof shown)[]) {
        if (!(refreshed as readonly string[]).includes(key)) expect(screen.getByText(shown[key][0])).toBeTruthy();
      }
    });
  });

  describe("year categories", () => {
    function CategoriesProbe() {
      useEvents();
      const { data: page } = useYearPage(2026, "");
      const { data: categories } = useYearCategories(2026);
      return (
        <>
          <p>Year: {page?.total}</p>
          <p>Categories: {categories?.map((c) => c.label).join(", ")}</p>
        </>
      );
    }

    const shown = {
      year: ["Year: €100.00", "Year: €200.00"],
      categories: ["Categories: Old category", "Categories: New category"],
    } as const;

    beforeEach(() => {
      mocked.yearPage.mockResolvedValue(yearPage({ total: "€100.00" }));
      mocked.yearCategories.mockResolvedValue([categoryChoice({ label: "Old category" })]);
    });

    it.each([
      ["hidden_items", ["year", "categories"]],
      ["tax_years", ["year", "categories"]],
      ["entries", ["year"]],
      ["accounts", []],
    ] as const)("when data_changed names the %s table, refetches %j and keeps the rest", async (table, refreshed) => {
      renderWithQuery(<CategoriesProbe />);
      for (const [old] of Object.values(shown)) await screen.findByText(old);
      mocked.yearPage.mockResolvedValue(yearPage({ total: "€200.00" }));
      mocked.yearCategories.mockResolvedValue([categoryChoice({ label: "New category" })]);

      await emitDataChanged([table]);

      for (const key of refreshed) expect(await screen.findByText(shown[key][1])).toBeTruthy();
      for (const key of Object.keys(shown) as (keyof typeof shown)[]) {
        if (!(refreshed as readonly string[]).includes(key)) expect(screen.getByText(shown[key][0])).toBeTruthy();
      }
    });
  });

  describe("today", () => {
    function TodayProbe() {
      useEvents();
      const { data: today } = useToday();
      return <p>Today: {today?.next?.title ?? "nothing open"}</p>;
    }

    beforeEach(() => {
      mocked.todayView.mockResolvedValue(todayView({ next: step({ title: "Old step" }) }));
    });

    it.each(["answers", "tax_years", "accounts", "vendors", "hidden_items"])("refetches the next step when data_changed names the %s table", async (table) => {
      renderWithQuery(<TodayProbe />);
      await screen.findByText("Today: Old step");
      mocked.todayView.mockResolvedValue(todayView({ next: step({ title: "New step" }) }));

      await emitDataChanged([table]);

      expect(await screen.findByText("Today: New step")).toBeTruthy();
    });
  });

  describe("subscriptions", () => {
    function SubscriptionsProbe() {
      useEvents();
      const { data: view } = useSubscriptions("");
      const { data: detail } = useSubscription("sub-1");
      const { data: count } = useMatchCount(subscriptionForm());
      return (
        <>
          <p>List: {view?.overview.monthly}</p>
          <p>Detail: {detail?.name}</p>
          <p>Count: {count?.text}</p>
        </>
      );
    }

    const shown = {
      list: ["List: Old summary", "List: New summary"],
      detail: ["Detail: Old Name", "Detail: New Name"],
      count: ["Count: Old count", "Count: New count"],
    } as const;

    beforeEach(() => {
      mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ overview: subscriptionsOverview({ monthly: "Old summary" }) }));
      mocked.subscriptionDetail.mockResolvedValue(subscriptionDetail({ name: "Old Name" }));
      mocked.subscriptionMatchCount.mockResolvedValue(matchCount({ text: "Old count", count: 1 }));
    });

    it.each(["subscriptions", "plans", "decisions"])("refetches the list, the detail and the match count when data_changed names the %s table", async (table) => {
      renderWithQuery(<SubscriptionsProbe />);
      for (const [old] of Object.values(shown)) await screen.findByText(old);
      mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ overview: subscriptionsOverview({ monthly: "New summary" }) }));
      mocked.subscriptionDetail.mockResolvedValue(subscriptionDetail({ name: "New Name" }));
      mocked.subscriptionMatchCount.mockResolvedValue(matchCount({ text: "New count", count: 2 }));

      await emitDataChanged([table]);

      for (const [, fresh] of Object.values(shown)) expect(await screen.findByText(fresh)).toBeTruthy();
    });

    it("refetches the list and the detail but keeps the match count when data_changed names the tax_years table", async () => {
      renderWithQuery(<SubscriptionsProbe />);
      for (const [old] of Object.values(shown)) await screen.findByText(old);
      mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ overview: subscriptionsOverview({ monthly: "New summary" }) }));
      mocked.subscriptionDetail.mockResolvedValue(subscriptionDetail({ name: "New Name" }));
      mocked.subscriptionMatchCount.mockResolvedValue(matchCount({ text: "New count", count: 2 }));

      await emitDataChanged(["tax_years"]);

      expect(await screen.findByText("List: New summary")).toBeTruthy();
      expect(await screen.findByText("Detail: New Name")).toBeTruthy();
      expect(screen.getByText("Count: Old count")).toBeTruthy();
    });

    it("refetches the detail but keeps the list when data_changed names the accounts table", async () => {
      renderWithQuery(<SubscriptionsProbe />);
      for (const [old] of Object.values(shown)) await screen.findByText(old);
      mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ overview: subscriptionsOverview({ monthly: "New summary" }) }));
      mocked.subscriptionDetail.mockResolvedValue(subscriptionDetail({ name: "New Name" }));

      await emitDataChanged(["accounts"]);

      expect(await screen.findByText("Detail: New Name")).toBeTruthy();
      expect(screen.getByText("List: Old summary")).toBeTruthy();
    });

    it("keeps the subscriptions when data_changed names an unrelated table", async () => {
      renderWithQuery(<SubscriptionsProbe />);
      for (const [old] of Object.values(shown)) await screen.findByText(old);
      mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ overview: subscriptionsOverview({ monthly: "New summary" }) }));

      await emitDataChanged(["vendors"]);

      expect(screen.getByText("List: Old summary")).toBeTruthy();
    });
  });

  describe("today", () => {
    function TodayProbe() {
      useEvents();
      const { data } = useToday();
      return <p>Today: {data?.next?.title ?? "nothing open"}</p>;
    }

    const open = (title: string) => mocked.todayView.mockResolvedValue(todayView({ next: step({ title }) }));

    it.each(["decisions", "documents", "statements", "subscriptions"])("refetches Today when data_changed names the %s table", async (table) => {
      open("Old step");
      renderWithQuery(<TodayProbe />);
      await screen.findByText("Today: Old step");
      open("New step");

      await emitDataChanged([table]);

      expect(await screen.findByText("Today: New step")).toBeTruthy();
    });

    it("refetches Today and every other query when the settings change", async () => {
      function EverythingProbe() {
        useEvents();
        const { data: today } = useToday();
        const { data: subscriptions } = useSubscriptions("");
        const { data: year } = useYearPage(2026, "");
        return (
          <>
            <p>Today: {today?.next?.title ?? "nothing open"}</p>
            <p>Subscriptions: {subscriptions?.overview.monthly}</p>
            <p>Year: {year?.total}</p>
          </>
        );
      }
      open("Old step");
      mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ overview: subscriptionsOverview({ monthly: "Old summary" }) }));
      mocked.yearPage.mockResolvedValue(yearPage({ total: "€100.00" }));
      renderWithQuery(<EverythingProbe />);
      await screen.findByText("Today: Old step");
      await screen.findByText("Subscriptions: Old summary");
      await screen.findByText("Year: €100.00");
      open("New step");
      mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ overview: subscriptionsOverview({ monthly: "New summary" }) }));
      mocked.yearPage.mockResolvedValue(yearPage({ total: "€200.00" }));
      await waitFor(() => expect(events.listening("settings_changed")).toBeGreaterThan(0));

      await act(async () => events.emit("settings_changed", null));

      expect(await screen.findByText("Today: New step")).toBeTruthy();
      expect(await screen.findByText("Subscriptions: New summary")).toBeTruthy();
      expect(await screen.findByText("Year: €200.00")).toBeTruthy();
    });
  });

  describe("notifications", () => {
    function NotificationsProbe() {
      useEvents();
      const { data: permission } = useNotificationPermission();
      const { data: today } = useToday();
      return (
        <>
          <p>Permission: {permission}</p>
          <p>Today: {today?.next?.title ?? "nothing open"}</p>
        </>
      );
    }

    it("refetches the permission and Today when notifications_changed arrives", async () => {
      mocked.notificationPermission.mockResolvedValue("temporary");
      mocked.todayView.mockResolvedValue(todayView({ next: step({ title: "Old step" }) }));
      renderWithQuery(<NotificationsProbe />);
      await screen.findByText("Permission: temporary");
      await screen.findByText("Today: Old step");
      mocked.notificationPermission.mockResolvedValue("persistent");
      mocked.todayView.mockResolvedValue(todayView());
      await waitFor(() => expect(events.listening("notifications_changed")).toBeGreaterThan(0));

      await act(async () => events.emit("notifications_changed", null));

      expect(await screen.findByText("Permission: persistent")).toBeTruthy();
      expect(await screen.findByText("Today: nothing open")).toBeTruthy();
    });

    it("keeps the permission when data_changed names an unrelated table", async () => {
      mocked.notificationPermission.mockResolvedValue("temporary");
      renderWithQuery(<NotificationsProbe />);
      await screen.findByText("Permission: temporary");
      mocked.notificationPermission.mockResolvedValue("persistent");

      await emitDataChanged(["documents"]);

      expect(screen.getByText("Permission: temporary")).toBeTruthy();
    });
  });

  describe("commands", () => {
    function CommandsProbe() {
      useEvents();
      const { data } = useCommands();
      return <p>Shortcuts: {data?.map((c) => c.shortcut ?? "none").join(", ")}</p>;
    }

    it("refetches the commands when commands_changed arrives", async () => {
      mocked.listCommands.mockResolvedValue([{ id: "go:today", title: "Go to Today", shortcut: "⌘1", binding: "Mod+1", defaultBinding: "Mod+1" }]);
      renderWithQuery(<CommandsProbe />);
      await screen.findByText("Shortcuts: ⌘1");
      mocked.listCommands.mockResolvedValue([{ id: "go:today", title: "Go to Today", shortcut: "⌘⇧T", binding: "Mod+Shift+T", defaultBinding: "Mod+1" }]);
      await waitFor(() => expect(events.listening("commands_changed")).toBeGreaterThan(0));

      await act(async () => events.emit("commands_changed", null));

      expect(await screen.findByText("Shortcuts: ⌘⇧T")).toBeTruthy();
    });
  });

  describe("profiles", () => {
    function ProfilesProbe() {
      useEvents();
      const { data } = useProfiles();
      return <p>Profiles: {data?.profiles.map((p) => p.name).join(", ")}</p>;
    }

    it("refetches the profiles when profiles_changed arrives", async () => {
      mocked.profilesList.mockResolvedValue({ active: "p1", profiles: [{ id: "p1", name: "Demo" }] });
      renderWithQuery(<ProfilesProbe />);
      await screen.findByText("Profiles: Demo");
      mocked.profilesList.mockResolvedValue({ active: "p1", profiles: [{ id: "p1", name: "Alex" }] });
      await waitFor(() => expect(events.listening("profiles_changed")).toBeGreaterThan(0));

      await act(async () => events.emit("profiles_changed", null));

      expect(await screen.findByText("Profiles: Alex")).toBeTruthy();
    });
  });

  describe("profile switch", () => {
    function SwitchProbe() {
      useEvents();
      const { data } = useAccounts();
      return <p>Accounts: {data?.map((a) => a.name).join(", ")}</p>;
    }

    it("goes back to Today and shows the new profile's data when profile_switched arrives", async () => {
      useStore.setState({ route: { page: "subscriptions" }, back: [{ route: HOME, filter: "", scroll: 0 }], filter: "rent" });
      renderWithQuery(<SwitchProbe />);
      await screen.findByText("Accounts: Private");
      mocked.listAccounts.mockResolvedValue([account({ id: "acc-9", name: "Joint" })]);
      await waitFor(() => expect(events.listening("profile_switched")).toBeGreaterThan(0));

      await act(async () => events.emit("profile_switched", null));

      expect(await screen.findByText("Accounts: Joint")).toBeTruthy();
      const s = useStore.getState();
      expect(s.route).toEqual(HOME);
      expect(s.back).toEqual([]);
      expect(s.filter).toBe("");
    });

    it("refetches queries that no event names, since every query is reset", async () => {
      function Everything() {
        useEvents();
        const { data: payslips } = usePayslipsYear(2026);
        return <p>Panel: {payslips?.homeOfficeDays}</p>;
      }
      mocked.payslipsYear.mockResolvedValue(payslipsYear({ homeOfficeDays: "Old days" }));
      renderWithQuery(<Everything />);
      await screen.findByText("Panel: Old days");
      mocked.payslipsYear.mockResolvedValue(payslipsYear({ homeOfficeDays: "New days" }));
      await waitFor(() => expect(events.listening("profile_switched")).toBeGreaterThan(0));

      await act(async () => events.emit("profile_switched", null));

      expect(await screen.findByText("Panel: New days")).toBeTruthy();
    });
  });

  describe("file check", () => {
    function IntegrityProbe() {
      useEvents();
      const { data: check } = useLastFileCheck();
      const { data: groups } = useStatus();
      return (
        <>
          <p>Problems: {check ? check.problems.length : "none run"}</p>
          <p>Status: {groups?.map((g) => g.title).join(", ")}</p>
        </>
      );
    }

    it("refetches the last check and the status when files_checked arrives", async () => {
      mocked.filesLastCheck.mockResolvedValue(null);
      mocked.statusView.mockResolvedValue([statusGroup({ title: "Old group" })]);
      renderWithQuery(<IntegrityProbe />);
      await screen.findByText("Problems: none run");
      await screen.findByText("Status: Old group");
      mocked.filesLastCheck.mockResolvedValue(lastFileCheck({ problems: [fileProblem()] }));
      mocked.statusView.mockResolvedValue([statusGroup({ title: "New group" })]);
      await waitFor(() => expect(events.listening("files_checked")).toBeGreaterThan(0));

      await act(async () => events.emit("files_checked", null));

      expect(await screen.findByText("Problems: 1")).toBeTruthy();
      expect(await screen.findByText("Status: New group")).toBeTruthy();
    });

    it("refetches the status when data_changed names the documents table", async () => {
      mocked.statusView.mockResolvedValue([statusGroup({ title: "Old group" })]);
      renderWithQuery(<IntegrityProbe />);
      await screen.findByText("Status: Old group");
      mocked.statusView.mockResolvedValue([statusGroup({ title: "New group" })]);

      await emitDataChanged(["documents"]);

      expect(await screen.findByText("Status: New group")).toBeTruthy();
    });
  });

  describe("coverage", () => {
    function CoverageProbe() {
      useEvents();
      const { data } = useCoverage();
      return <p>Coverage: {data?.accounts.map((a) => a.last).join(", ")}</p>;
    }

    it.each(["tax_years", "documents", "entries", "others", "payslips"])("refetches the coverage when data_changed names the %s table", async (table) => {
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ last: "Old coverage" })] }));
      renderWithQuery(<CoverageProbe />);
      await screen.findByText("Coverage: Old coverage");
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ last: "New coverage" })] }));

      await emitDataChanged([table]);

      expect(await screen.findByText("Coverage: New coverage")).toBeTruthy();
    });
  });

  describe("status", () => {
    function StatusProbe() {
      useEvents();
      const { data } = useStatus();
      const { data: accounts } = useAccounts();
      return (
        <>
          <p>Status: {data?.map((g) => g.title).join(", ")}</p>
          <p>Accounts: {accounts?.map((a) => a.name).join(", ")}</p>
        </>
      );
    }

    it.each([[["documents"]], [["entries"]], [["no_such_table"]], [["no_such_table", "other_unknown"]], [[]]])("refetches the status when data_changed names %j", async (tables) => {
      mocked.statusView.mockResolvedValue([statusGroup({ title: "Old group" })]);
      renderWithQuery(<StatusProbe />);
      await screen.findByText("Status: Old group");
      mocked.statusView.mockResolvedValue([statusGroup({ title: "New group" })]);

      await emitDataChanged(tables);

      expect(await screen.findByText("Status: New group")).toBeTruthy();
    });

    it("keeps the queries of known tables when data_changed names only an unknown table", async () => {
      renderWithQuery(<StatusProbe />);
      await screen.findByText("Accounts: Private");
      mocked.listAccounts.mockResolvedValue([]);
      mocked.statusView.mockResolvedValue([statusGroup({ title: "New group" })]);

      await emitDataChanged(["no_such_table"]);

      expect(await screen.findByText("Status: New group")).toBeTruthy();
      expect(screen.getByText("Accounts: Private")).toBeTruthy();
    });
  });

  describe("a change arriving while a refetch runs", () => {
    function AccountsProbe() {
      useEvents();
      const { data } = useAccounts();
      return <p>Accounts: {data?.map((a) => a.name).join(", ")}</p>;
    }

    it("ends with the data of the second change when the first refetch answers late with older data", async () => {
      renderWithQuery(<AccountsProbe />);
      await screen.findByText("Accounts: Private");
      let answerLate!: (accounts: ReturnType<typeof account>[]) => void;
      mocked.listAccounts.mockResolvedValue([account({ name: "Private" }), account({ id: "acc-2", name: "Savings" })]);
      mocked.listAccounts.mockImplementationOnce(() => new Promise((resolve) => (answerLate = resolve)));

      await emitDataChanged(["accounts"]);
      await emitDataChanged(["accounts"]);
      await act(async () => answerLate([account({ name: "Private" })]));

      expect(await screen.findByText("Accounts: Private, Savings")).toBeTruthy();
      await waitFor(() => expect(screen.getByText("Accounts: Private, Savings")).toBeTruthy());
    });
  });

  describe("one event naming several tables", () => {
    function SeveralProbe() {
      useEvents();
      const { data: doc } = useDocument("doc-1");
      const { data: vendors } = useVendors();
      const { data: options } = useDocumentLineOptions("doc-1", "", true);
      const { data: page } = useYearPage(2026, "");
      return (
        <>
          <p>Document: {doc?.title}</p>
          <p>Vendors: {vendors?.vendors.map((v) => v.name).join(", ")}</p>
          <p>Options: {options?.map((o) => o.title).join(", ")}</p>
          <p>Year: {page?.total}</p>
        </>
      );
    }

    it("refetches every query that any of the tables names, though they share keys", async () => {
      mocked.documentView.mockResolvedValue(documentView({ title: "Old Invoice" }));
      mocked.vendorsView.mockResolvedValue(vendorsView({ vendors: [vendorView({ name: "Old Vendor" })] }));
      mocked.documentLineOptions.mockResolvedValue([lineChoice({ title: "Old Line" })]);
      mocked.yearPage.mockResolvedValue(yearPage({ total: "€100.00" }));
      renderWithQuery(<SeveralProbe />);
      for (const old of ["Document: Old Invoice", "Vendors: Old Vendor", "Options: Old Line", "Year: €100.00"]) await screen.findByText(old);
      mocked.documentView.mockResolvedValue(documentView({ title: "New Invoice" }));
      mocked.vendorsView.mockResolvedValue(vendorsView({ vendors: [vendorView({ name: "New Vendor" })] }));
      mocked.documentLineOptions.mockResolvedValue([lineChoice({ title: "New Line" })]);
      mocked.yearPage.mockResolvedValue(yearPage({ total: "€200.00" }));

      await emitDataChanged(["documents", "vendors"]);

      expect(await screen.findByText("Document: New Invoice")).toBeTruthy();
      expect(await screen.findByText("Vendors: New Vendor")).toBeTruthy();
      expect(await screen.findByText("Options: New Line")).toBeTruthy();
      expect(await screen.findByText("Year: €200.00")).toBeTruthy();
    });
  });

  describe.each(["day_changed", "window_opened"] as const)("%s", (event) => {
    function DateProbe() {
      useEvents();
      const { data: today } = useToday();
      const { data: cov } = useCoverage();
      const { data: subscriptions } = useSubscriptions("");
      const { data: detail } = useSubscription("sub-1");
      const { data: archive } = useArchive(2026);
      const { data: page } = useYearPage(2026, "");
      const { data: years } = useTaxYears();
      const { data: status } = useStatus();
      const { data: vendors } = useVendors();
      const { data: rules } = useLineRules();
      return (
        <>
          <p>Today: {today?.next?.title}</p>
          <p>Coverage: {cov?.accounts.map((a) => a.last).join(", ")}</p>
          <p>Subscriptions: {subscriptions?.overview.monthly}</p>
          <p>Detail: {detail?.name}</p>
          <p>Archive: {archive?.map((a) => a.title).join(", ")}</p>
          <p>Year: {page?.total}</p>
          <p>Years: {years?.map((y) => y.ruleset).join(", ")}</p>
          <p>Status: {status?.map((g) => g.title).join(", ")}</p>
          <p>Vendors: {vendors?.vendors.map((v) => v.name).join(", ")}</p>
          <p>Rules: {rules?.groups.flatMap((g) => g.rules.map((r) => r.label)).join(", ")}</p>
        </>
      );
    }

    const setUp = (tag: "Old" | "New") => {
      mocked.todayView.mockResolvedValue(todayView({ next: step({ title: `${tag} step` }) }));
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ last: `${tag} coverage` })] }));
      mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ overview: subscriptionsOverview({ monthly: `${tag} summary` }) }));
      mocked.subscriptionDetail.mockResolvedValue(subscriptionDetail({ name: `${tag} Name` }));
      mocked.archiveList.mockResolvedValue([archivedDocument({ title: `${tag} Archived` })]);
      mocked.yearPage.mockResolvedValue(yearPage({ total: tag === "Old" ? "€100.00" : "€200.00" }));
      mocked.listTaxYears.mockResolvedValue([{ year: 2026, state: "open", ruleset: `${tag} ruleset` }]);
      mocked.statusView.mockResolvedValue([statusGroup({ title: `${tag} group` })]);
      mocked.vendorsView.mockResolvedValue(vendorsView({ vendors: [vendorView({ name: `${tag} Vendor` })] }));
      mocked.rulesView.mockResolvedValue(rulesView({ groups: [{ title: "Ignore", rules: [ruleView({ label: `${tag} rule` })] }] }));
    };

    it("refetches the views that follow the calendar and leaves the others alone", async () => {
      setUp("Old");
      renderWithQuery(<DateProbe />);
      await screen.findByText("Rules: Old rule");
      await screen.findByText("Vendors: Old Vendor");
      await screen.findByText("Status: Old group");
      await screen.findByText("Years: Old ruleset");
      setUp("New");
      await waitFor(() => expect(events.listening(event)).toBeGreaterThan(0));

      await act(async () => events.emit(event, null));

      for (const fresh of ["Today: New step", "Coverage: New coverage", "Subscriptions: New summary", "Detail: New Name", "Archive: New Archived", "Year: €200.00", "Years: New ruleset", "Status: New group"]) {
        expect(await screen.findByText(fresh)).toBeTruthy();
      }
      expect(screen.getByText("Vendors: Old Vendor")).toBeTruthy();
      expect(screen.getByText("Rules: Old rule")).toBeTruthy();
    });
  });

  describe("backup state", () => {
    function BackupProbe() {
      useEvents();
      const { data } = useBackupIncluded();
      return <p>Backup: {String(data)}</p>;
    }

    it("reads the backup state again when window_opened arrives, as it changes outside the app", async () => {
      mocked.backupIncluded.mockResolvedValue(true);
      renderWithQuery(<BackupProbe />);
      await screen.findByText("Backup: true");
      mocked.backupIncluded.mockResolvedValue(false);
      await waitFor(() => expect(events.listening("window_opened")).toBeGreaterThan(0));

      await act(async () => events.emit("window_opened", null));

      expect(await screen.findByText("Backup: false")).toBeTruthy();
    });

    it("keeps the backup state when data_changed arrives", async () => {
      mocked.backupIncluded.mockResolvedValue(true);
      renderWithQuery(<BackupProbe />);
      await screen.findByText("Backup: true");
      mocked.backupIncluded.mockResolvedValue(false);

      await emitDataChanged(["documents"]);

      expect(screen.getByText("Backup: true")).toBeTruthy();
    });
  });

  describe("a change arriving while the window is hidden", () => {
    function AccountsProbe() {
      useEvents();
      const { data } = useAccounts();
      return <p>Accounts: {data?.map((a) => a.name).join(", ")}</p>;
    }

    const showWindow = (state: "hidden" | "visible") => {
      Object.defineProperty(document, "visibilityState", { configurable: true, get: () => state });
      document.dispatchEvent(new Event("visibilitychange"));
    };

    afterEach(() => {
      Reflect.deleteProperty(document, "visibilityState");
    });

    it("keeps the shown data until the window shows again, then reads the new data", async () => {
      renderWithQuery(<AccountsProbe />);
      await screen.findByText("Accounts: Private");
      await act(async () => showWindow("hidden"));
      mocked.listAccounts.mockResolvedValue([account({ name: "Private" }), account({ id: "acc-2", name: "Savings" })]);

      await emitDataChanged(["accounts"]);

      expect(screen.getByText("Accounts: Private")).toBeTruthy();

      await act(async () => showWindow("visible"));

      expect(await screen.findByText("Accounts: Private, Savings")).toBeTruthy();
    });

    it("keeps the shown data while the window stays hidden after a visibility change", async () => {
      renderWithQuery(<AccountsProbe />);
      await screen.findByText("Accounts: Private");
      await act(async () => showWindow("hidden"));
      mocked.listAccounts.mockResolvedValue([account({ name: "Private" }), account({ id: "acc-2", name: "Savings" })]);
      await emitDataChanged(["accounts"]);

      await act(async () => showWindow("hidden"));

      expect(screen.getByText("Accounts: Private")).toBeTruthy();
    });
  });

  it("ignores tables it shows nothing of", async () => {
    renderWithQuery(<Probe />);
    await screen.findByText("Accounts: Private");
    mocked.listAccounts.mockResolvedValue([]);
    mocked.listTaxYears.mockResolvedValue([]);

    await emitDataChanged(["documents"]);

    expect(screen.getByText("Accounts: Private")).toBeTruthy();
    expect(screen.getByText("Years: 2026")).toBeTruthy();
  });
});
