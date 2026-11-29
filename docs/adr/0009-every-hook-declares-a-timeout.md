# ADR 0009 — Every hook declares a timeout

- **Status:** Accepted
- **Date:** 2026-11-28

## Context
A command hook's default timeout is 600 seconds, so a hung hook stalls the session for ten minutes.

## Decision
The hook registry in the binary gives every bushido hook an explicit `timeout`: 10 seconds for the guards and `reinject`, 120 for `post-edit`, 600 for `stop-gate`, which runs the whole gate. The installer writes it into `settings.json`, and a test asserts each registered hook carries one.

## Alternatives
- **The default:** unbounded in practice for a hook that only reads a command.

## Consequences
A gate that takes longer than 600 seconds is cancelled and its output discarded.
Revisit when: the gate's runtime approaches the limit.
