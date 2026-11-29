# ADR 0005 — `stop-gate` keeps Claude working until `just check` passes

- **Status:** Accepted; ADR 0021: a project with a justfile on a machine without `just` is an error, not a project without the recipe
- **Date:** 2026-11-28

## Context
A turn that changed code is not done until the gate passes. Running it on every stop, including turns that changed nothing, wastes minutes and can loop.

## Decision
`stop-gate` is a Stop hook. It does nothing when `stop_hook_active` is true, when the project has no `check` recipe, or when `git status --porcelain` is empty. Otherwise it runs `just check`. On failure it prints the last 60 lines to stderr and exits 2, which prevents Claude from stopping and sends the output back. Its timeout is 600 seconds.

## Alternatives
- **Run the gate on every stop:** wasteful on a read-only turn.
- **Rely on the prose rule "done means `just check` passes":** nothing enforces it.

## Consequences
A project whose gate is slow pays that cost at the end of every turn that changed files.
Revisit when: gate time makes turns impractical, which would argue for a faster subset, not for dropping the hook.
