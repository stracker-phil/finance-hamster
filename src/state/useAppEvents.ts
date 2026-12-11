import { useLaunchEvents } from "@burrow/ui";
import { api, type LaunchEvent } from "../api";
import { openPlace } from "../links/place";
import { showError } from "../lib/undoToast";

function handleLaunchEvent(event: LaunchEvent) {
  if (event.type === "error") showError(event.message);
  else if (event.type === "open") openPlace(event.place, event.filter);
}

/** Handles the launch events Rust held until the page listened, then every later one, one at a time. */
export function useAppEvents() {
  useLaunchEvents<LaunchEvent>({
    listen: (handle) => api.listen("launch", handle),
    ready: api.launchListen,
    handle: handleLaunchEvent,
    onError: showError,
  });
}
