import type { PayslipField, PayslipMonth, PayslipTotal, PayslipView, PayslipsYear } from "../api";

export const MONTH_NAMES = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
export const MONTH_NAMES_WITH_L16 = [...MONTH_NAMES, "Annual payslip (L16)"];

/** A demo month of a year's payslips without a payslip, with `patch` applied. */
export function payslipMonth(month: number, patch: Partial<PayslipMonth> = {}): PayslipMonth {
  return { month, name: MONTH_NAMES[month - 1], id: null, payout: null, hasPdf: false, bank: null, bankNote: "", ...patch };
}

/** A demo month that has a payslip with its PDF, with `patch` applied. */
export function payslipMonthWith(month: number, patch: Partial<PayslipMonth> = {}): PayslipMonth {
  return payslipMonth(month, { id: `ps-${month}`, payout: "€2,400.00", hasPdf: true, ...patch });
}

/** The 13th month entry, the annual payslip (L16), without a payslip, with `patch` applied. */
export function annualMonth(patch: Partial<PayslipMonth> = {}): PayslipMonth {
  return payslipMonth(13, { name: "Annual payslip (L16)", ...patch });
}

/** A demo total of the year's payslips with no check mark, with `patch` applied. */
export function payslipTotal(patch: Partial<PayslipTotal> = {}): PayslipTotal {
  return { label: "Gross", value: "€30,000.00", check: null, checkNote: "", ...patch };
}

/** A demo year of payslips, open: twelve months, those in `filled` (by month number) holding payslips, the count text following them, with `patch` applied. */
export function payslipsYear(patch: Partial<PayslipsYear> & { filled?: Record<number, Partial<PayslipMonth>> } = {}): PayslipsYear {
  const { filled = {}, ...rest } = patch;
  const months = Array.from({ length: 12 }, (_, i) => (filled[i + 1] ? payslipMonthWith(i + 1, filled[i + 1]) : payslipMonth(i + 1)));
  const count = `${Object.keys(filled).length} of 12 payslips`;
  return { year: 2026, open: true, months, totals: [payslipTotal(), payslipTotal({ label: "Tax", value: "€6,000.00" })], homeOfficeDays: null, count, ...rest };
}

/** A demo amount field of the payslip form, with `patch` applied. */
export function payslipField(patch: Partial<PayslipField> = {}): PayslipField {
  return { name: "gross", label: "Gross pay", hint: "Line 210", value: "", placeholder: "", check: null, checkNote: "", ...patch };
}

/** A demo payslip of July 2026 in an open year, with `patch` applied. */
export function payslipView(patch: Partial<PayslipView> = {}): PayslipView {
  return {
    id: "ps-7",
    year: 2026,
    month: 7,
    title: "Payslip July 2026",
    heading: "This month",
    open: true,
    pdf: "hash-1",
    amounts: [payslipField(), payslipField({ name: "tax", label: "Income tax", hint: "Line 260", value: "480,00" })],
    homeOfficeDays: "",
    homeOfficeHint: "",
    note: "",
    monthNames: MONTH_NAMES,
    ...patch,
  };
}
