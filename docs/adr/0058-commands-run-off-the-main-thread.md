# 0058. Data commands run off the main thread

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `main-thread-only-dispatches`).
Changed 2026-12-11: Settings, shortcuts and the PDF preview's lookup moved off the main thread too.

## Context

Tauri runs a command written as a plain `fn` on the main thread. Hamster's commands were almost all plain:
every save, file hash, PDF text read and journal append blocked the main thread, and with it every redraw of
the window and the native PDF preview. Each write also re-read all of `journal.jsonl` to find its last line,
so a save got slower with every entry ever made.

## Decision

- Every command that reads or writes data, settings, shortcuts, files or PDFs is an `async fn`, so Tauri runs
  it on its thread pool; the window keeps drawing while it works. Only commands that drive the window stay
  plain: the PDF preview's show, move and hide (their order matters) and the command catalog.
- The preview finds and checks its PDF in `pdf_view_prepare` (async), which returns a token; the plain
  `pdf_view_show` places it. Only the newest token shows, so a preview the page has moved on from never
  appears.
- A write appends to `journal.jsonl` without reading it: `Db` remembers the last line's `seq` after launch and
  after each append (`journal::append_after`). After a failed append it forgets it, and the next write reads
  the file once to catch up, as at launch.

- Rejected (2026-12-11): Settings, shortcuts and the preview's show as plain commands: they wait for the
  database lock or a file, and with them the window.

## Consequences

- A save costs the same whether the journal has a hundred lines or a million.
- Two commands can now run at once; `Db` already takes one lock per read and per write, so each stays whole.
- A line removed from `journal.jsonl` while the app runs is not restored by the next write; the next launch
  restores it, and Settings → Status reports it until then.
