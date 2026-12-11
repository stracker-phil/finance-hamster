import { useEffect } from "react";
import { api, type LaunchEvent } from "../api";
import { openPlace } from "../links/place";
import { showError } from "../lib/undoToast";

function apply(events: LaunchEvent[]) {
  for (const event of events) {
    if (event.type === "error") showError(event.message);
    else if (event.type === "open") openPlace(event.place, event.filter);
  }
}

/** Takes the launch events queued before the page listened, then every later batch. */
export function useAppEvents() {
  useEffect(() => {
    let active = true;
    const take = () => {
      api.takeLaunchEvents().then(
        (events) => {
          if (active) apply(events);
        },
        (e: unknown) => {
          if (active) showError(e);
        },
      );
    };
    take();
    const unlisten = api.listen("launch", take);
    return () => {
      active = false;
      void unlisten.then((stop) => stop());
    };
  }, []);
}
