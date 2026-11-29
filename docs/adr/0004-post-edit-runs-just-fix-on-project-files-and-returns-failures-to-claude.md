# ADR 0004 — `post-edit` runs `just fix` on project files and returns failures to Claude

- **Status:** Accepted; ADR 0021: a project with a justfile on a machine without `just` is an error, not a project without the recipe
- **Date:** 2026-11-28

## Context
Per-file formatting feedback right after an edit keeps the gate cheap at the end. A file outside the project, such as a scratch file or another repository, is not this project's to format.

## Decision
`post-edit` is a PostToolUse hook on Edit and Write. When the edited path is under `CLAUDE_PROJECT_DIR` and the project's `justfile` has a `fix` recipe, it runs `just fix <file>`. On failure it prints the last 40 lines to stderr and exits 2. In any other case it does nothing.

## Alternatives
- **Run the formatter directly:** couples the hook to one tool. The `just fix` contract names it.
- **Exit 0 with a warning:** Claude never sees stderr from a hook that exits 0.

## Consequences
Exit 2 from PostToolUse shows stderr to Claude after the tool has run (documented, and observed by `tests/probe.sh`).
Revisit when: a language other than shell gives the hook a structured way to report a failure.
