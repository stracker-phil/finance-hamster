import type { ReactNode } from "react";
import { EmptyState } from "@burrow/ui";

/** A page that has nothing to show yet, over the whole page; `children` is its action. */
export function EmptyPage({ title, text, icon, children }: { title: string; text: string; icon?: ReactNode; children?: ReactNode }) {
  return (
    <div className="empty-page">
      <EmptyState title={title} text={text} icon={icon}>
        {children}
      </EmptyState>
    </div>
  );
}
