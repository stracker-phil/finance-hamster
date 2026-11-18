import { useEffect } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { Stepper } from "../components/Stepper";
import { useT } from "../i18n";
import { routeOf } from "../lib/targets";
import { placeIn, prefetchDetail, usePdfSequence, type Origin } from "../queries/neighbours";
import { parentOf, pdfSourceOf, type Route } from "../state/route";
import { useStore, type Visit } from "../state/store";

/** The list the page was opened from, when the visit before it is that list: its filter and order count. */
export function originOf(route: Route, from: Visit | undefined): Origin {
  const year = route.page === "document" ? route.year : null;
  const list = parentOf(route);
  const opened = from?.route;
  const fromList = !!opened && !!list && opened.page === list.page && (opened.page !== "year" || (list.page === "year" && opened.year === list.year));
  return {
    year,
    query: fromList ? from.filter : "",
    byMonth: fromList && opened.page === "year" && opened.view === "months",
  };
}

const currentId = () => {
  const source = pdfSourceOf(useStore.getState().route);
  return source?.id ?? "";
};

/** `‹ 3 of 12 ›` on a document's page: steps through the list it was opened from without going back to it. The
 *  list is read once on entering and kept while stepping, so a document changed meanwhile keeps its place. It shows
 *  from the start, its arrows disabled until the list is known, so the header never shifts. */
export function DocumentStepper({ route }: { route: Route }) {
  const source = pdfSourceOf(route);
  const from = useStore((s) => s.back.at(-1));
  const { data: sequence } = usePdfSequence(source?.kind ?? "document", originOf(route, from));
  const place = placeIn(sequence, source?.id ?? "");
  const client = useQueryClient();
  const text = useT().components;
  // Each step reads the route at the moment it runs, so two quick steps move two places.
  const step = (by: -1 | 1) => () => {
    const now = placeIn(sequence, currentId());
    const target = by < 0 ? now?.previous : now?.next;
    if (target) useStore.getState().replaceRoute(routeOf(target));
  };
  const { previous, next } = place ?? { previous: null, next: null };
  useEffect(() => {
    for (const target of [previous, next]) {
      const neighbour = target && pdfSourceOf(routeOf(target));
      if (neighbour) prefetchDetail(client, neighbour);
    }
  }, [client, previous, next]);
  return (
    <Stepper
      label={text.documents}
      text={place ? text.position(place.at, place.total) : ""}
      width={10}
      previousLabel={text.previousDocument}
      nextLabel={text.nextDocument}
      onPrevious={previous ? step(-1) : undefined}
      onNext={next ? step(1) : undefined}
    />
  );
}
