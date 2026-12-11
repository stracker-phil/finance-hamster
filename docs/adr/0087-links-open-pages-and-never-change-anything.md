# 0087. Links open pages and never change anything

## Status

Accepted (2026-11-20). Inherited from the family catalog (app-blueprint: `links-navigate-and-prefill`).
Changed 2026-11-20: replaces 0047 (2026-11-15), which registered no URL scheme; that record had dropped the
links clause of 0008 (2026-11-13).
Changed 2026-12-11: a profile link switches without asking, off the main thread.

## Context

The owner bookmarks places with Hookmark: a document, a tax year in its FinanzOnline view, an account narrowed to
the open lines matching "amazon". Hookmark asks each app for the address of what is in front (a per-app "Get
Address" script returning `[title](url)`) and later hands that URL to macOS to open. Any web page can open a
registered URL scheme too, so a link must be harmless whoever opens it.

## Decision

- Hamster registers `finance-hamster://` (the debug build `finance-hamster-debug://`; `links::SCHEME`,
  `macos/links.plist`), named so it can't collide with other apps called Hamster.
- A link is `<scheme>://<profile>/<page>/<id>?<view and filters>` and names one page exactly as the window's
  routes do, with the header's filter text and, on the Account page, its line filter.
- Opening a link only navigates: it may switch to the profile it names, if that profile exists, and shows the
  page. The switch needs no confirmation; what waited in the Import or Add sheet is let go. It runs off the
  main thread, as opening and migrating a database can take seconds. It never writes, never runs a command
  and never shows anything outside the window. A link Hamster can't read says so and changes nothing.
- The window tells Rust which page it shows; `hamster link [--markdown]` prints it, Edit → Copy Link to This
  Page (⌥⌘C) copies it, and `hamster open <url>` opens one. Hookmark's Get Address script is one line:
  `do shell script "hamster link --markdown"`.
- Outside callers that need to act use the CLI (`hamster run <id>`), which asks the running app over its
  private socket (ADR 0009).

- Rejected: links that run an allowlist of command ids (0008): any web page could run them.
- Rejected: no URL scheme at all (0047): Hookmark and other bookmarks need an address to open.

## Consequences

- Any page, filter and profile can be bookmarked in Hookmark or anywhere else and comes back exactly.
- A web page can open a Hamster link; the worst it can do is show another page or switch to another existing
  profile.
- A link to a document that was deleted opens its page's "missing" state.
