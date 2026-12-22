# 0121. Burrow components with texts take them from Hamster's i18n

## Status

Accepted (2026-12-11). Hamster's own.

## Context

Burrow's components that show texts of their own (Cancel, Details, Try Again, a menu's name, a field's range
message, Settings' search) carry English defaults and take a `texts` prop. Hamster shows every text in
English and German (ADR 0050). A page that renders a Burrow component without `texts` shows English in a
German window, and nothing fails: the default fills the gap.

## Decision

- Every Burrow component that has texts of its own gets them from `useT()` in exactly one Hamster file, and
  every other file imports that file, never the Burrow component.
- The overlays used across the app have a wrapper in `src/components/`: `ConfirmSheet` (with `confirm` and
  `ConfirmHost`), `Toasts`, `ErrorBoundary`, `MenuHost`. The wrappers also hold Hamster's variations: a crash
  is logged. `Modal` has no texts and is used directly; since Burrow 0.14 a sheet stays open on a press beside
  it by default, the variation Hamster's `Modal` wrapper existed for.
- A component used in one place is wrapped by the Hamster file that places it, passing `texts` there:
  `Palette` in `palette/CommandPalette.tsx`, `SettingsWindow` in `windows/settings/SettingsApp.tsx`, and the
  Settings kit's default pages and rows with texts (`AboutPage`, `DataFolderRow`, `LogFolderRow`,
  `AppearanceRow`, `AccentRow`, `StatusValue`, `NumberField`, `ShortcutsPage`) in their page under
  `settings/pages/`.
- Imported directly, anywhere: components that draw only the texts their props give (`PopUpButton`,
  `SegmentedControl`, `Popover`, `TooltipHost`, the Settings blocks and plain fields), and Burrow's functions
  and hooks. Their texts come from `useT()` or `t()` at the call site like any other.

## Consequences

- A new Burrow component with texts gets its wrapper, or its one placing file, in the step that adopts it.
- A Burrow upgrade that adds a text to a component changes one file per component.
- No lint rule checks the imports; `rg '@burrow/ui' src` lists them for review.

## Rejected

- Importing Burrow's components everywhere and passing `texts` at each call site: one forgotten prop shows
  English in German.
- Setting Burrow's defaults globally: Burrow has no global text table, and the language changes at run time.
- A wrapper for every Burrow component: those without texts would gain a file that only re-exports them.
