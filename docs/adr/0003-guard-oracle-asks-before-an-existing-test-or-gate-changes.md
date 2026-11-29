# ADR 0003 — `guard-oracle` asks before an existing test or gate changes

- **Status:** Accepted
- **Date:** 2026-11-28

## Context
Tests and the gate that runs them are the oracle. Changing one to make a failing change pass defeats it, but a legitimate change to the oracle also happens.

## Decision
`guard-oracle` is a PreToolUse hook on Edit and Write. For an existing file whose project-relative path matches the oracle patterns it returns `permissionDecision: "ask"` with a reason that tells Claude to state why the assertion or gate is wrong. The patterns cover test directories and files, the `justfile`, `.github/workflows/`, the gate configs (`.pre-commit-config.yaml`, `deny.toml`, `clippy.toml`, `rustfmt.toml`) and `.claude/{settings.json,oracle-paths,hooks/}`. A new file is allowed. `.md`, `.txt` and `.rst` files never ask. A project adds extended-regex patterns, one per line, in `.claude/oracle-paths`.

## Alternatives
- **Block outright:** a human sometimes must change the oracle, and a block leaves no way to do it.
- **A prose rule only:** nothing stops a change made in haste.
- **Ask for new tests too:** writing a new test is always welcome.

## Consequences
Every edit to an existing test prompts. Documentation is exempt, so a test written as Markdown is not protected.
Revisit when: the prompts are common enough that people approve them without reading.
