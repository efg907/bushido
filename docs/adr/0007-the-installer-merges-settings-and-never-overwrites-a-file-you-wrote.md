# ADR 0007 — The installer merges settings and never overwrites a file you wrote

- **Status:** Accepted
- **Date:** 2026-11-28

## Context
`~/.claude/settings.json` holds the user's own permissions, hooks and keys. Order matters in the permission lists: a gitignore-style `!` carve-out such as `Read(!.env.example)` applies only to rules before it in the same list.

## Decision
The installer merges `settings.json` as follows: the user's keys win, each permission list is a union that keeps order, and the hook groups bushido owns (identified by the hooks it ships) are replaced by this version's while the user's own are kept. A file that would change is first copied to `~/.claude/backups/bushido-<time>/`. A re-run that changes nothing writes nothing. Existing project files and an existing `~/.claude/CLAUDE.md` are left alone and reported. `--dry-run` shows the diff and writes nothing.

## Alternatives
- **Overwrite `settings.json`:** destroys the user's configuration.
- **Print instructions to merge by hand:** error-prone, and it cannot be tested.

## Consequences
An upgrade replaces bushido's own hook entries, so a local edit to one is lost. The backup holds it.
Revisit when: Claude Code supports a drop-in settings directory, which makes the merge unnecessary.
