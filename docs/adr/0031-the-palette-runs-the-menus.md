# 0031. The palette runs the menus

## Status

Accepted (2026-11-13). Inherited from the family catalog (app-blueprint: `palette-runs-the-menus`); reference implementation: Taskboard ADR 0043.
Changed 2026-12-11: drawn by Burrow's `Palette`; it lists the Rust command catalog, then matching documents and bank lines.

## Context

⌘K must offer every action without a second list to maintain.

## Decision

⌘K (`palette/CommandPalette.tsx` on Burrow's `Palette`) lists every command of the Rust catalog the menu bar runs (`commands::list`, through `useCommands`), with its key, then the documents and bank lines the text matches (`search.rs`). Ranked on the page by Burrow's `ranked`: prefix, word start, every word, letters in order.

- Rejected: A separate palette list.

## Consequences

- A new menu item is in the palette for free.
