# 0111. A deleted profile stays as a zip

## Status

Accepted (2026-12-03). Hamster's own. Refines ADR 0060 (profiles).

## Context

Profiles made to try something out, or for a person who no longer needs one, stayed in the switcher for good.
Persistence says nothing disappears by accident, and an agent or a script must not delete a person's data on
its own.

## Decision

- `hamster profile delete <name>` is the only way to delete a profile; the app has no button for it.
- The CLI first asks the owner to type the profile's exact name, at a terminal only: without one (a pipe, a
  script) it refuses before anything is sent (`profiles/cli.rs` `confirm_delete`).
- The profile the app opens can't be deleted; switch to another one first. So the last profile always stays.
- The folder is packed into `profiles/<name>-<id>-<n>.zip` in the data folder (`n` counts up from 1 until the name
  is free), readable by the owner only; then the profile leaves `profiles.json` and its folder is removed. The
  zip is made with `/usr/bin/ditto`, so no zip crate is needed.
- A running app answers the request like any other profile change and refreshes the switcher.

- Rejected: the Trash: it empties on its own; a zip in the data folder keeps the data until the owner removes it.

## Consequences

- Bringing a profile back is manual: unzip its folder into `profiles/` and add it to `profiles.json`.
