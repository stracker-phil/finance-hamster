import { useT } from "../i18n";
import { CheckMark } from "../payslips/CheckMark";
import { usePayslipsYear } from "../queries/payslips";
import { useStore } from "../state/store";

/** The tax year's sidebar (ADR 0056): the year by its payslips, the annual payslip's values when there is one
 *  (ADR 0067), else the months summed. Payslips are added and changed in Dokumente → Lohnzettel. */
export function PayslipPanel({ year }: { year: number }) {
  const { data } = usePayslipsYear(year);
  const text = useT().payslips;
  const navigate = useStore((s) => s.navigate);
  return (
    <aside className="year-inspector scroller" aria-label={text.yourYear}>
      <h3 className="year-inspector__title">{text.yourYear}</h3>
      {data && (
        <>
          <dl className="year-inspector__totals">
            {data.totals.map((t) => (
              <div key={t.label} className="payslip-total">
                <dt>{t.label}</dt>
                <dd className="payslip-total__value">
                  {t.value}
                  <CheckMark check={t.check} note={t.checkNote} />
                </dd>
              </div>
            ))}
            <div className="payslip-total">
              <dt>{text.homeOfficeDays}</dt>
              <dd className="payslip-total__value">
                {data.homeOfficeDays ?? "–"}
                <CheckMark check={null} note="" />
              </dd>
            </div>
          </dl>
          <p className="add-doc__hint">{data.count}</p>
          <button type="button" className="link-btn" onClick={() => navigate({ page: "documents", tab: "payslips" })}>
            {text.allPayslips}
          </button>
        </>
      )}
    </aside>
  );
}
