import type { AccountStatements, AddPreview, ArchivedDocument, DeletionView, DepreciationView, DocumentGroup, HistoryEntry, DocumentRowView, DocumentView, Estimate, LineChoice, OpenDocument, OtherGroup, OtherListRow, OtherView, StatementFact, StatementListRow, StatementView, VendorView, VendorsView } from "../api";

/** A demo draft document with a payment date, one linked bank line and an estimate, with `patch` applied. */
export function documentView(patch: Partial<DocumentView> = {}): DocumentView {
  return {
    id: "doc-1",
    title: "Demo Cloud Ltd · DEM-2026-1109",
    state: "draft",
    file: "Documents/Inbox/demo-cloud-1109.pdf",
    payDate: "2026-11-10",
    year: 2026,
    lines: [lineChoice()],
    paid: "€121.23",
    paidFromLines: true,
    paidText: null,
    paidPlaceholder: "0.00",
    vendor: "Demo Cloud Ltd",
    vendors: [
      { name: "Demo Cloud Ltd", detail: "2 documents" },
      { name: "Example Market", detail: "1 document" },
    ],
    items: [
      { key: "kz-169", label: "KZ 169 · Digital work equipment", kz: "169" },
      { key: "kz-720", label: "KZ 720 · Training", kz: "720" },
    ],
    itemKey: "kz-169",
    workShare: 100,
    estimate: estimate({ workShare: 100, defaultShare: 100, anv: "€121.23", formula: null }),
    note: "",
    invoiceAmount: null,
    invoiceCurrency: "EUR",
    invoiceRate: null,
    missing: [],
    finishedOn: null,
    excludedOn: null,
    excludeReason: null,
    depreciation: null,
    standing: { nextYear: null, others: [] },
    ...patch,
  };
}

/** A demo History line of a document, with `patch` applied. */
export function historyEntry(patch: Partial<HistoryEntry> = {}): HistoryEntry {
  return { kind: "changed", text: "Vendor: Demo Cloud → Demo Cloud Ltd", when: "13 Nov 2026, 14:32", document: "Demo Cloud Ltd", documentId: "doc-1", ...patch };
}

/** A demo excluded document of the Archive, deletable by default, with `patch` applied. */
export function archivedDocument(patch: Partial<ArchivedDocument> = {}): ArchivedDocument {
  return { id: "doc-3", title: "Sample Books", file: "Documents/2026/sample-books.pdf", reason: "Duplicate of another invoice", excluded: "Excluded 2 Nov 2026", deletable: true, deletableNote: null, ...patch };
}

/** A demo entry of the deletion log, with `patch` applied. */
export function deletionView(patch: Partial<DeletionView> = {}): DeletionView {
  return { title: "Sample Books", file: "sample-books.pdf", dates: "Added 2 Mar 2026 · deleted 13 Nov 2026", reason: "Scanned twice", ...patch };
}

/** A demo row of the Documents list, with `patch` applied. */
export function documentRow(patch: Partial<DocumentRowView> = {}): DocumentRowView {
  return { id: "doc-1", title: "Demo Cloud Ltd", sub: "10 Nov · KZ 169 Digital work equipment", state: "finished", anv: "€121.23", ...patch };
}

/** A demo group of the Documents list (Tax year 2026), with `patch` applied. */
export function documentGroup(patch: Partial<DocumentGroup> = {}): DocumentGroup {
  return { title: "Tax year 2026", year: 2026, count: "1 document", total: "€121.23", documents: [documentRow()], ...patch };
}

/** A demo row of the Statements tab, with `patch` applied. */
export function statementListRow(patch: Partial<StatementListRow> = {}): StatementListRow {
  return { id: "st-10", title: "Nr. 010/2026", period: "1 Nov 2026 – 10 Nov 2026", closing: "€1,675.86", lines: "42 lines", ...patch };
}

/** A demo account of the Statements tab with one statement, with `patch` applied. */
export function accountStatements(patch: Partial<AccountStatements> = {}): AccountStatements {
  return { accountId: "acc-1", name: "Private", statements: [statementListRow()], ...patch };
}

/** A demo fact of a statement, with `patch` applied. */
export function statementFact(patch: Partial<StatementFact> = {}): StatementFact {
  return { label: "Closing balance", value: "€1,675.86", ...patch };
}

/** A demo statement of the Private account with its facts, with `patch` applied. */
export function statementView(patch: Partial<StatementView> = {}): StatementView {
  return {
    id: "st-10",
    accountId: "acc-1",
    title: "Private · Nr. 010/2026",
    facts: [statementFact({ label: "Account", value: "Private" }), statementFact({ label: "Period", value: "1 Nov 2026 – 10 Nov 2026" }), statementFact()],
    ...patch,
  };
}

/** A demo row of the Other tab, with `patch` applied. */
export function otherListRow(patch: Partial<OtherListRow> = {}): OtherListRow {
  return { id: "other-1", title: "Demo Lease", date: "10 Nov 2026", ...patch };
}

/** A demo group of the Other tab (2026), with `patch` applied. */
export function otherGroup(patch: Partial<OtherGroup> = {}): OtherGroup {
  return { title: "2026", year: 2026, documents: [otherListRow()], ...patch };
}

/** A demo other document with a date and a note, with `patch` applied. */
export function otherView(patch: Partial<OtherView> = {}): OtherView {
  return { id: "other-1", title: "Demo Lease", date: "2026-11-10", note: "Signed copy", exportYear: null, exportYears: [2026, 2025], ...patch };
}

/** A demo vendor of Settings → Vendors, with `patch` applied. */
export function vendorView(patch: Partial<VendorView> = {}): VendorView {
  return { id: "ven-1", name: "Demo Cloud Ltd", detail: "2 documents · KZ 169", defaultItemKey: null, unused: false, ...patch };
}

/** A demo vendors view with two vendors, with `patch` applied. */
export function vendorsView(patch: Partial<VendorsView> = {}): VendorsView {
  return {
    vendors: [vendorView(), vendorView({ id: "ven-2", name: "Example Market", detail: "1 document · KZ 720", unused: false })],
    items: [
      { key: "kz-169", label: "KZ 169 · Digital work equipment", kz: "169" },
      { key: "kz-720", label: "KZ 720 · Training", kz: "720" },
    ],
    ...patch,
  };
}

/** A demo draft without a bank line, offered for a missing invoice's line, with `patch` applied. */
export function openDocument(patch: Partial<OpenDocument> = {}): OpenDocument {
  return { id: "doc-7", title: "Demo Cloud Ltd", detail: "Draft · €121.23", ...patch };
}

/** A demo bank line offered as the payment of an invoice, with `patch` applied. */
export function lineChoice(patch: Partial<LineChoice> = {}): LineChoice {
  return { id: "line-1", title: "Demo Cloud Ltd", day: "10 Nov 2026", detail: "Business · Tue, 10 Nov · USD 129.00", amount: "−€121.23", ...patch };
}

/** A demo invoice read and waiting in the Add document sheet, with `patch` applied. */
export function addPreview(patch: Partial<AddPreview> = {}): AddPreview {
  return {
    token: "add-1",
    fileName: "invoice-demo-1109.pdf",
    nearDuplicate: null,
    vendor: "Demo Cloud Ltd",
    vendorFromPdf: true,
    items: [
      { key: "kz-169", label: "KZ 169 · Digital work equipment", kz: "169" },
      { key: "kz-720", label: "KZ 720 · Training", kz: "720" },
    ],
    itemKey: "kz-169",
    itemWhy: "last used for Demo Cloud Ltd",
    lines: [lineChoice(), lineChoice({ id: "line-2", title: "Example Market", detail: "Business · Mon, 9 Nov · EUR 12.00", amount: "−€12.00" })],
    ...patch,
  };
}

/** A demo depreciation of a €1,500.00 purchase over three years by the rules, with `patch` applied. */
export function depreciationView(patch: Partial<DepreciationView> = {}): DepreciationView {
  return {
    cost: "€1,500.00",
    years: 3,
    rule: "3 years for computer in ruleset 2026 v1",
    own: false,
    why: "€1,500.00 is above the GWG limit, so it is spread over its useful life",
    slices: [
      { year: 2026, amount: "€250.00", note: "half year", frozen: false },
      { year: 2027, amount: "€500.00", note: null, frozen: false },
      { year: 2028, amount: "€500.00", note: null, frozen: false },
      { year: 2029, amount: "€250.00", note: null, frozen: false },
    ],
    ...patch,
  };
}

/** A demo estimate of what an invoice counts as, with `patch` applied. */
export function estimate(patch: Partial<Estimate> = {}): Estimate {
  return { workShare: 60, defaultShare: 60, anv: "€72.74", formula: "€121.23 · 60 % for work", gwg: null, ...patch };
}
