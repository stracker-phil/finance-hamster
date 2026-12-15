import { DiagnosticsGroups } from "@burrow/ui";
import { useStatus } from "../../queries/integrity";
import { useT } from "../../i18n";

/** A health check computed on this Mac. */
export function StatusPage() {
  const { data: groups } = useStatus();
  const text = useT().settings.status;
  if (!groups) return null;
  return (
    <DiagnosticsGroups
      groups={groups.map((group) => ({ title: group.title, anchor: `status-${group.id}`, rows: group.rows, empty: text.nothing }))}
      texts={text}
    />
  );
}
