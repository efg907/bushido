# ADR 0012 — Guards fail closed when they cannot parse their input

- **Status:** Accepted
- **Date:** 2026-11-28

## Context
A guard that cannot read its input either lets the call through or stops it. Claude Code documents exit 2 as the code that blocks a `PreToolUse` call and sends stderr to Claude. Any other non-zero exit lets the call proceed.

## Decision
`guard-bash` and `guard-oracle` exit 2 with a message that says what failed and how to fix it when the hook input is not the documented JSON, when `.claude/oracle-paths` cannot be read, or when one of its lines is not a regular expression.

## Alternatives
- **Fail open (exit 1):** a protocol change in Claude Code would silently disable the guards.

## Consequences
A malformed `.claude/oracle-paths` line blocks every edit to an existing file until it is fixed. The message names the line.
Revisit when: the guards need to run on a protocol they cannot parse and blocking becomes unworkable.
