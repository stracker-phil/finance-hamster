// Re-exports the IPC types generated from Rust (`bun run types`); everything defined below is frontend-only.
export type * from "./types.gen";
import type { AppError as BurrowAppError } from "@burrow/ui";
import type { AddReady, DataChanged, ErrorKind, ImportReady, LaunchEvent } from "./types.gen";

/** An error from Rust (`{ kind, message, field? }`, ADR 0003). */
export type AppError = BurrowAppError<ErrorKind>;

/** The app as macOS knows it (the bundle's name and version). */
export interface AppInfo {
  name: string;
  version: string;
}

/** Every event Rust emits (`src-tauri/src/events.rs`) with its payload. */
export interface EventPayloads {
  /** A launch request; Rust holds them until the page calls `launchListen`. */
  launch: LaunchEvent;
  /** A hidden window was shown again (the main window tells every window, Settings only itself). */
  window_opened: null;
  /** The local date changed while the app ran. */
  day_changed: null;
  /** The main window carries out this page command (menu, shortcut, palette, CLI). */
  run_command: string;
  /** The Settings window shows this page or row. */
  open_settings: string;
  /** A write changed these tables. */
  data_changed: DataChanged;
  /** `settings.json` changed. */
  settings_changed: null;
  /** A profile was added or renamed. */
  profiles_changed: null;
  /** The app opened another profile; every view of the old one is stale. */
  profile_switched: null;
  /** A dropped statement was read, or refused. */
  import_ready: ImportReady;
  add_ready: AddReady;
  /** Files dragged over the main window could be dropped there (a PDF among them); false once they leave. */
  drop_hover: boolean;
  /** A check of the stored PDFs finished. */
  files_checked: null;
  /** Newer ECB rates arrived; a document showing a rate reads it again. */
  rates_changed: null;
  /** A shortcut changed; the commands list reads it again. */
  commands_changed: null;
  /** What macOS allows Hamster's notifications changed. */
  notifications_changed: null;
}

export type EventName = keyof EventPayloads;
