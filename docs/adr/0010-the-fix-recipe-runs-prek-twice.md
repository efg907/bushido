# ADR 0010 — The `fix` recipe runs prek twice

- **Status:** Accepted
- **Date:** 2026-11-28

## Context
prek exits non-zero when an autofixer rewrites a file, even though the rewrite succeeded. `post-edit` treats a non-zero exit from `just fix` as a failure to report to Claude (ADR 0004).

## Decision
The `fix` recipe in the project `justfile` runs `prek run --files` once with its output discarded, then again. The second run exits zero when the first pass fixed everything and non-zero only when something is still broken.

## Alternatives
- **Run once:** every autofix would be reported to Claude as a failure.
- **Ignore the exit code:** a file that is still broken would pass.

## Consequences
Every edit pays for two prek runs on one file.
Revisit when: prek has an option to exit zero after a successful fix.
