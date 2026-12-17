# 0122. The sidebar carries the brown signature hue

## Status

Accepted (2026-12-15). Inherits the family decision `app-identity`. Changed 2026-12-17: the tint keeps the
window's lightness instead of mixing.

## Context

The family's apps share one layout and one sidebar; side by side on the screen they look alike. Each app has
one signature hue no sibling uses; Hamster's is brown.

## Decision

- Each palette defines `--app-hue`, Apple's system brown of its mode (`src/styles/palettes/light.css`,
  `dark.css`).
- The main window's sidebar (`--sidebar-bg`) and the Settings window's page list (`--settings-nav-bg`, read by
  Burrow's Settings layout) are the hue at the window surface's OKLCH lightness with 6% of its chroma in light,
  12% in dark: `oklch(from var(--app-hue) L calc(c * p) h)`.
- Nothing else takes the hue. The accent stays the owner's choice (ADR 0026); data colors stay data.
- The contrast tests resolve the tinted surfaces and check the sidebar's text and year tiles on them.

- Rejected: `color-mix(in oklch, var(--window-bg), var(--app-hue) N%)` (until 2026-12-17): it also mixes in
  the hue's lightness, which lifts the dark sidebar above the window.

## Consequences

Hamster tells itself apart from its siblings at a glance without a logo or a colored band. Burrow has no
`--app-hue` yet, so the tokens are Hamster's own until it does.
