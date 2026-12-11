import { useState } from "react";
import { AccountForm } from "../accounts/AccountForm";
import { useUpdateSettings } from "../queries/settings";
import { useOpenTaxYears } from "../queries/taxYears";
import { startImport } from "../statements/importFlow";
import { useT } from "../i18n";
import { ProfileSwitcher } from "../shell/ProfileSwitcher";

interface Props {
  onAccountAdded: () => void;
  onDone: () => void;
}

/** The first launch, without the sidebar: add the first account, then import the first statement or skip; or set
 *  the profile up without transactions, for documents and tax years only (ADR 0109). The profile switcher stays
 *  reachable, so a new, empty profile can go back to another. */
export function FirstRun({ onAccountAdded, onDone }: Props) {
  const [step, setStep] = useState<"account" | "statement">("account");
  const year = useOpenTaxYears().at(0);
  const text = useT().pages.firstRun;
  const { mutate } = useUpdateSettings();
  return (
    <div className="first-run scroller">
      <div className="first-run__titlebar" data-tauri-drag-region>
        <ProfileSwitcher />
      </div>
      <div className="first-run__card">
        <div className="first-run__step">{text.step(step === "account" ? 1 : 2)}</div>
        {step === "account" ? (
          <>
            <h1>{text.accountTitle}</h1>
            <p>{text.accountText}</p>
            <div className="first-run__alternative">
              <p>{text.noTransactionsText}</p>
              <button type="button" className="btn" onClick={() => mutate({ transactions: false })}>
                {text.noTransactions}
              </button>
            </div>
            <AccountForm
              submitLabel={text.continue}
              onSaved={() => {
                onAccountAdded();
                setStep("statement");
              }}
            />
          </>
        ) : (
          <>
            <h1>{text.statementTitle}</h1>
            <p>{text.statementText}</p>
            {year !== undefined && <p>{text.ready(year)}</p>}
            <div className="actions">
              <button type="button" className="btn" onClick={onDone}>
                {text.skip}
              </button>
              <button type="button" className="btn btn--primary" onClick={startImport}>
                {text.import}
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
