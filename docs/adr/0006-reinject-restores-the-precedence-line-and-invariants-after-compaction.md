# ADR 0006 — `reinject` restores the precedence line and invariants after compaction

- **Status:** Accepted
- **Date:** 2026-11-28

## Context
Compaction is lossy, and the facts that must survive it are the ones a long session most needs.

## Decision
`reinject` is a SessionStart hook with the matcher `compact`. It prints the precedence order, with the reminder that done means `just check` passes, and then the contents of `.claude/invariants.md` if the project has one.

## Alternatives
- **Rely on `CLAUDE.md`:** it is loaded again, but a long project file buries three to five facts.
- **Inject on every session start:** the instructions already load then, and it would repeat them.

## Consequences
`invariants.md` costs context every time it is injected, so the template tells a project to keep it short.
Revisit when: compaction keeps project instructions intact.
