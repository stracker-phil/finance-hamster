import { Group, Row, StatusValue } from "@burrow/ui";
import { useStatus } from "../../queries/integrity";
import { useT } from "../../i18n";

/** A health check computed on this Mac; a group still empty says so (Burrow's `DiagnosticsGroups` has no such row). */
export function StatusPage() {
  const { data: groups } = useStatus();
  const text = useT().settings.status;
  return groups?.map((group) => (
    <Group key={group.id} title={group.title} anchor={`status-${group.id}`} list>
      {group.rows.length === 0 && <Row label={text.nothing} />}
      {group.rows.map((row) => (
        <Row key={row.label} label={row.label} description={row.detail}>
          <StatusValue label={row.label} value={row.value} tone={row.tone} copyText={row.copyText ?? undefined} texts={text} />
        </Row>
      ))}
    </Group>
  ));
}
