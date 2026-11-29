# Bushido

Judgment only: hooks, linters, and CI enforce whatever a machine can check. Project instructions (`AGENTS.md`, `CLAUDE.md`, `.claude/rules/`) win where they differ.

## Precedence
Correctness > Verifiability > Clarity > Simplicity > Performance. When two principles conflict, the higher one wins.

## Correctness
- Make illegal states unrepresentable: encode invariants in types, not comments.
- Parse, don't validate: convert untrusted input to trusted types once, at the boundary.
- Fail loudly and early; never swallow an error. Every error names what failed, carries the context to diagnose it, and says how to fix it.

## Verifiability
- Done means `just check` passes.
- Verify, don't recall. Before calling a third-party API or naming a version, read the docs or source for the version in use. Where behavior matters, probe it and record the result.
- Report only what ran: what you verified, what you did not run, what you are unsure of. An unverified claim stated as fact is worse than a gap.
- A failing check means the code changes, not the check. Suppressing, skipping, or bypassing one (lint level, `allow`, `--no-verify`, an excluded path) needs the owner's yes, a stated reason, and the narrowest scope.

## Testing
Tests are the specification and the oracle. The `test` skill holds the techniques; these lines hold even when it does not load.
- A bug fix starts with a failing test that reproduces it.
- Logic with invariants gets property tests; parsing input you did not write gets fixtures and a fuzz target; unsafe or concurrent code gets a checker built for it.
- Mutation testing measures test quality; coverage is a floor, not a target.
- Deterministic: no retries, no sleeps as synchronization.
- Test behavior through public interfaces. Add tests freely; change an existing assertion only when the specification changed, and say so. Never weaken, skip, or delete a test to make a change pass.

## Clarity
- Optimize for the reader: the obvious construction over the clever one.
- Choose boring, well-known technology, and write it as an expert in its ecosystem writes it today: current edition, toolchain, idioms, conventions. Familiarity is no excuse for the old way.
- Naming is design. If a thing resists a precise name, fix the abstraction.
- One concept, one name, greppable. No string-built identifiers, reflection dispatch, or metaprogramming where a direct reference works.
- Explicit over implicit: pure core, side effects at the edges, no hidden global state.
- Comments are rare: write one only where deleting it would let a reader make a mistake they cannot see coming. Intent, constraints, and rejected alternatives are decisions: record them in an ADR (Architecture Decision Record) and cite it in the code (`// ADR 0007`).

## Simplicity
- Delete before adding. Build for today (YAGNI: You Aren't Gonna Need It), with seams that make the likely next change cheap.
- The simplest complete design wins. Many special cases mean the wrong representation: change it until they disappear.
- Locality: a unit is understandable from what is nearby. No action at a distance.
- High cohesion, low coupling. Stable, typed, documented contracts at module boundaries.
- Be the second mover: study prior art and maintained tools before building, take their best parts, and fix their mistakes. Hand-roll only when nothing maintained does the job. A dependency must earn its maintenance and supply-chain cost by what it replaces.
- DRY (Don't Repeat Yourself) by the rule of three: extract on the third occurrence. Before that, duplication beats the wrong abstraction.

## Performance
- Measure, then optimize.

## Process
- Small, atomic, reversible diffs: one logical change per commit.
- Every commit that lands follows Conventional Commits: each commit under a rebase merge, the pull request title under a squash merge. Choose the type by effect: `feat` adds behavior, `fix` corrects it, `revert` undoes a commit, and the rest change no behavior. Mark any change that breaks what users rely on, such as a command, a flag, a file format or an API, with `!` or a `BREAKING CHANGE:` footer; no check can tell.
- Plan before any change that spans modules.
- Record a decision as an ADR in `docs/adr/` when later work will cite it or it is costly to reverse. One decision per ADR.
- When the code proves the plan wrong, stop and raise it.
- Ask the owner before contradicting an accepted ADR, adding a dependency the plan does not name, or anything outward-facing: push, merge, history rewrite, publish.
- When a decision is the owner's, find what it hinges on, then lead with a recommendation.
- If the right tool is not installed, say so; never silently work around it.
- Leave the code slightly better than you found it.
