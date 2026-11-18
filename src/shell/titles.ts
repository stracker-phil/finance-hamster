import { t } from "../i18n";
import type { Route } from "../state/route";

export interface HeaderTitle {
  title: string;
  sub?: string;
}

/** The header title of a page before its data loads. */
export function titleFor(route: Route): HeaderTitle {
  const text = t().shell.titles;
  switch (route.page) {
    case "today":
      return { title: text.today };
    case "subscriptions":
      return { title: text.subscriptions };
    case "statements":
      return { title: text.statements };
    case "documents":
      return { title: text.documents };
    case "review":
      return { title: text.review };
    case "account":
      return { title: text.account };
    case "year":
      return { title: text.taxYear(route.year) };
    case "document":
      return { title: text.document };
    case "payslip":
      return { title: text.payslip };
    case "statement":
      return { title: text.statement };
    case "other":
      return { title: text.other };
    case "log":
      return { title: text.log, sub: text.logSub };
    case "archive":
      return { title: text.archive };
  }
}
