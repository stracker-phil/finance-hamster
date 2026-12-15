# 0122. The sidebar carries the brown signature hue

## Status

Accepted (2026-12-15). Inherits the family decision `app-identity`.

## Context

The family's apps share one layout and one sidebar; side by side on the screen they look alike. Each app has
one signature hue no sibling uses; Hamster's is brown.

## Decision

- Each palette defines `--app-hue`, Apple's system brown of its mode (`src/styles/palettes/light.css`,
  `dark.css`).
- The main window's sidebar (`--sidebar-bg`) and the Settings window's page list (`--settings-nav-bg`, read by
  Burrow's Settings layout) mix the window surface with the hue in OKLCH: 6% in light, 12% in dark.
- Nothing else takes the hue. The accent stays the owner's choice (ADR 0026); data colors stay data.
- The contrast tests resolve the tinted surfaces and check the sidebar's text and year tiles on them.

## Consequences

Hamster tells itself apart from its siblings at a glance without a logo or a colored band. Burrow has no
`--app-hue` yet, so the tokens are Hamster's own until it does.
