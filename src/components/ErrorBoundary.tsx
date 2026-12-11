import type { ReactNode } from "react";
import { ErrorBoundary as BurrowErrorBoundary } from "@burrow/ui";
import { api } from "../api";
import { useT } from "../i18n";

const logCrash = (report: string) => void api.logFrontendError(report).catch(() => {});

/** Burrow's crash screen in the window's language; the crash goes to the log. */
export function ErrorBoundary({ children }: { children: ReactNode }) {
  const { somethingWrong, tryAgain } = useT().components;
  return (
    <BurrowErrorBoundary onCrash={logCrash} texts={{ title: somethingWrong, tryAgain }}>
      {children}
    </BurrowErrorBoundary>
  );
}
