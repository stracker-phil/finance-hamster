import { ArrowDown, ArrowUp, Check, TriangleAlert } from "lucide-react";
import type { PayslipCheck } from "../api";
import { useT } from "../i18n";

const CHECK_ICONS: Record<PayslipCheck, typeof Check> = { same: Check, up: ArrowUp, down: ArrowDown, odd: TriangleAlert };

/** How a payslip value compares with the ones it is checked against; its slot stays when there's no icon, so the
 *  value beside it never moves. */
export function CheckMark({ check, note }: { check: PayslipCheck | null; note: string }) {
  const text = useT().payslips;
  const Icon = check && CHECK_ICONS[check];
  return (
    <span className={check ? `payslip-check payslip-check--${check}` : "payslip-check"} title={note || undefined} aria-label={check ? `${text.checks[check]}: ${note}` : undefined} role={check ? "img" : undefined}>
      {Icon && <Icon size={14} />}
    </span>
  );
}
