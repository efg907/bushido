# ADR 0008 — The `Bash(just *)` allow rule lives in the project, not in user settings

- **Status:** Accepted
- **Date:** 2026-11-28

## Context
A `justfile` recipe is arbitrary shell. A user-level `Bash(just *)` allow would run any cloned repository's `justfile` without a prompt.

## Decision
The user layer ships no allow list. The project layer's `.claude/settings.json` allows `Bash(just *)`, `cargo check`, `cargo clippy` and `cargo test`.

## Alternatives
- **A global allow:** convenient, and unsafe for repositories the user did not write.

## Consequences
Each project opts in by installing the project layer.
Revisit when: Claude Code can scope an allow rule to a trusted repository.
