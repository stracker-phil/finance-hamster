# 0124. The TS test writer names Hamster's own test helpers

## Status

Accepted (2026-12-17).

## Context

The family template of `.claude/agents/write-ts-unit-test.md` names helpers Hamster's tests don't have
(`resetStore`, `src/test/now.ts`, `installCommands`/`runCommand`). An agent following them would write tests
that don't compile here.

## Decision

Hamster keeps its own version of `.claude/agents/write-ts-unit-test.md`: `useStore.setState` plus
`setLanguage("en")` in `beforeEach`, the fixtures in `src/test/settings.ts` and `src/test/commands.ts`, and
commands through `emit("run_command", …)` on a rendered `<App/>`. The rest of the file follows the template.

- Rejected: the template's wording, which names helpers Hamster does not have.

## Consequences

An alignment's drift check lists this file as different; this record says why, so it stays.
