import type { AttentionView, CategoryChoice, Elsewhere, KennzahlView, MonthView, QuestionView, YearPage, YearRow } from "../api";

/** A demo document row of the tax year page, with `patch` applied. */
export function yearRow(patch: Partial<YearRow> = {}): YearRow {
  return {
    id: "doc-1",
    kind: "document",
    title: "Demo Books Ltd",
    detail: "10 Nov · 60 % of €22.48",
    amount: "€13.49",
    draft: false,
    carriedFrom: null,
    kz: "720",
    attach: false,
    ...patch,
  };
}

/** A demo Kennzahl section with one row, with `patch` applied. */
export function kennzahlView(patch: Partial<KennzahlView> = {}): KennzahlView {
  return {
    key: "720",
    kz: "720",
    name: "Fachliteratur",
    label: "Work books",
    examples: "Books, journals",
    copy: "1228,40",
    total: "€1,000.00",
    rows: [yearRow()],
    hint: null,
    note: null,
    link: null,
    add: null,
    rate: null,
    reported: false,
    hidden: false,
    ...patch,
  };
}

/** A demo category choice of a year, with `patch` applied. */
export function categoryChoice(patch: Partial<CategoryChoice> = {}): CategoryChoice {
  return { key: "720", label: "Work books", examples: "Books, journals", shown: true, ...patch };
}

/** A demo question of an open year, with `patch` applied. */
export function questionView(patch: Partial<QuestionView> = {}): QuestionView {
  return { id: "commute", label: "Days worked from home", help: "Count whole days", unit: "days", placeholder: "", value: "", answered: false, source: null, wholeNumber: false, readOnly: false, ...patch };
}

/** A demo attention entry, with `patch` applied. */
export function attentionView(patch: Partial<AttentionView> = {}): AttentionView {
  return { kind: "draft", title: "Example Market", detail: "Still a draft", documentId: "doc-2", entryId: null, lineId: null, ...patch };
}

/** A demo month section, with `patch` applied. */
export function monthView(patch: Partial<MonthView> = {}): MonthView {
  return { label: "November", total: "€13.49", rows: [yearRow()], ...patch };
}

/** A demo tax year page, with `patch` applied. */
export function yearPage(patch: Partial<YearPage> = {}): YearPage {
  const keys = (patch.kennzahlen ?? [kennzahlView()]).map((item) => item.key);
  return {
    year: 2026,
    ruleset: "2026 v1",
    state: "open",
    total: "€1,228.40",
    progress: "Draft · 1 invoice missing",
    progressPercent: 60,
    pauschaleNote: null,
    refundEstimate: null,
    questions: [],
    attention: [],
    kennzahlen: [kennzahlView()],
    filingOrder: keys,
    filing: [{ step: 3, title: "Pendlerpauschale/-euro, Werbungskosten", groups: [{ title: "Werbungskosten", note: null, keys }] }],
    months: [monthView()],
    entryDate: "2026-11-05",
    archived: 0,
    ...patch,
  };
}

/** A demo search match, with `patch` applied. */
export function elsewhere(patch: Partial<Elsewhere> = {}): Elsewhere {
  return { label: "Pixelforge Ltd. invoice", place: "Tax year 2026", target: { page: "document", documentId: "doc-9", year: 2026 }, ...patch };
}
