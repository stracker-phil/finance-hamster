import type { Route } from "../state/route";
import { AccountPage } from "./AccountPage";
import { ArchivePage } from "./ArchivePage";
import { DocumentPage } from "./DocumentPage";
import { DocumentsPage } from "./DocumentsPage";
import { LogPage } from "./LogPage";
import { OtherPage } from "./OtherPage";
import { PayslipPage } from "./PayslipPage";
import { StatementPage } from "./StatementPage";
import { ReviewPage } from "./ReviewPage";
import { StatementsPage } from "./StatementsPage";
import { SubscriptionsPage } from "./SubscriptionsPage";
import { TodayPage } from "./TodayPage";
import { YearPage } from "./YearPage";

/** The body of the current page; a document's page and a tax year's start fresh for each document or year. */
export function PageBody({ route }: { route: Route }) {
  switch (route.page) {
    case "today":
      return <TodayPage />;
    case "subscriptions":
      return <SubscriptionsPage selected={route.subscriptionId} />;
    case "statements":
      return <StatementsPage year={route.year} />;
    case "documents":
      return <DocumentsPage tab={route.tab} />;
    case "review":
      return <ReviewPage key={route.accountId ?? ""} lineId={route.lineId} accountId={route.accountId} batch={route.batch} />;
    case "account":
      return <AccountPage key={route.accountId} accountId={route.accountId} statementId={route.statementId} lineId={route.lineId} edit={route.edit} />;
    case "year":
      return <YearPage key={route.year} year={route.year} attention={route.attention} view={route.view} />;
    case "document":
      return <DocumentPage key={route.documentId} documentId={route.documentId} />;
    case "statement":
      return <StatementPage key={route.statementId} statementId={route.statementId} />;
    case "other":
      return <OtherPage key={route.otherId} otherId={route.otherId} />;
    case "payslip":
      return <PayslipPage key={route.payslipId} payslipId={route.payslipId} />;
    case "log":
      return <LogPage key={route.year} year={route.year} />;
    case "archive":
      return <ArchivePage key={route.year} year={route.year} />;
  }
}
