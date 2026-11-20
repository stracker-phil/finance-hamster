import { useEffect } from "react";
import { api } from "../api";
import { useStore } from "../state/store";
import { placeOf } from "./place";

/** Tells Rust which page the window shows, so `hamster link` and Copy Link name it (ADR 0087). */
export function PlaceReporter({ title }: { title: string }) {
  const route = useStore((s) => s.route);
  const filter = useStore((s) => s.filter);
  const lineFilter = useStore((s) => s.lineFilter);
  useEffect(() => {
    api.linkHere(placeOf(route, lineFilter), filter.trim(), title).catch(() => undefined);
  }, [route, filter, lineFilter, title]);
  return null;
}
