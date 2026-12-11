# 0120. Tools run through one helper

## Status

Accepted (2026-12-11). Inherited from the family catalog (app-blueprint: `tools-run-through-one-helper`).

## Context

Hamster runs three macOS tools: `ditto` zips a deleted profile's folder, `open` hands a web address to the
browser, `tmutil` tells whether Time Machine backs up the data folder. Only `tmutil` had a timeout; a hung
`ditto` or `open` held a command's thread for good.

## Decision

- Every tool runs through `burrow_core::process::Run`: a timeout that stops the tool's process group, stdin
  closed, output capped. `ditto` gets ten minutes (a profile with many PDFs), `open` and `tmutil` five seconds.
- A blocking run inside an async command goes to `spawn_blocking`.
- Arguments from data are absolute paths or addresses `browser::web_url` accepted (http or https with a
  host), so none can start with `-`; `browser::open` refuses anything else.

## Consequences

A hung tool ends in an error instead of a stuck command. A new tool goes through `Run` and gets a row in
`docs/adapting.md`.

## Rejected

- `std::process::Command` at each call site: every caller would need its own timeout and kill.
