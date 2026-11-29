# ADR 0017 — `bushido update` replaces a project file the project has not edited

- **Status:** Accepted
- **Supersedes:** ADR 0007, for existing project files
- **Date:** 2026-11-28

## Context
ADR 0007 leaves existing project files alone. With the record of adopted templates (ADR 0014) bushido can tell when a file is `behind`: the template changed, and the file is byte for byte the text the project adopted. Replacing such a file loses no edit, yet under ADR 0007 every project had to take each such change by hand.

## Decision
`bushido update` replaces each `behind` file with the current template, after copying it to the run's backup directory, and records the template as adopted. It writes no other existing project file: a `diverged` file is reported for you to reconcile, and an `edited` or `untracked` file is left alone. It adds a template the project has never adopted, such as one a new version ships, but does not bring back a file the project deleted after adopting it. `bushido add` replaces nothing. `--dry-run` reports each replacement and writes nothing.

## Alternatives
- **Report only, as ADR 0007 had it:** each `behind` change then waits on a `bushido diff | git apply` by hand, in every project.
- **Merge the template's change into a `diverged` file (three-way, as copier does):** a merge can conflict inside a file that gates the project, such as the `justfile`, and nothing would review it before the next `just check`.

## Consequences
An update can change a project's `justfile` or `.claude/settings.json`, so the change shows in `git status` and goes through review like any other. This is dpkg's rule for configuration files: replace what the user has not touched, ask about what they have.
Revisit when: bushido can merge a template change and show the result for review before writing it.
