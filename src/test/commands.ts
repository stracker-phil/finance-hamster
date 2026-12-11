import type { CommandInfo } from "../api";

/** A few bus commands as `listCommands` returns them; each still has its default binding. */
export const COMMAND_LIST: CommandInfo[] = [
  { id: "go:today", title: "Go to Today", shortcut: "⌘1", binding: "Mod+1", defaultBinding: "Mod+1" },
  { id: "go:subscriptions", title: "Go to Subscriptions", shortcut: "⌘2", binding: "Mod+2", defaultBinding: "Mod+2" },
  { id: "app:settings", title: "Open Settings", shortcut: "⌘,", binding: "Mod+,", defaultBinding: "Mod+," },
  { id: "palette:open", title: "Command Palette", shortcut: "⌘K", binding: "Mod+K", defaultBinding: "Mod+K" },
  { id: "statement:import", title: "Import Statement…", shortcut: null, binding: null, defaultBinding: null },
];
