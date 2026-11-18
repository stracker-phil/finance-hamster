import type { PdfSource, Target } from "../api";
import { Stepper } from "../components/Stepper";
import { useT } from "../i18n";
import { routeOf } from "../lib/targets";
import { useNeighbours } from "../queries/neighbours";
import { useStore } from "../state/store";

/** Opens a neighbour in place of the current document, so leaving still returns to the list it came from. */
const open = (target: Target | null) => (target ? () => useStore.getState().replaceRoute(routeOf(target)) : undefined);

/** `‹ 3 of 12 ›` on a document's page: steps through its tab's list without going back to it. It shows from the
 *  start, its arrows disabled until the neighbours are known, so the header never shifts. */
export function DocumentStepper({ source, year }: { source: PdfSource; year: number | null }) {
  const { data } = useNeighbours(source, year);
  const text = useT().components;
  return (
    <Stepper
      label={text.documents}
      text={data?.position ?? ""}
      width={10}
      previousLabel={text.previousDocument}
      nextLabel={text.nextDocument}
      onPrevious={open(data?.previous ?? null)}
      onNext={open(data?.next ?? null)}
    />
  );
}
