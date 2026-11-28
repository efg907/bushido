# Bushido

Principles that need judgment. Hooks, linters, and CI already enforce anything a
machine can check, so it is not repeated here.

Project instructions (`AGENTS.md`, `CLAUDE.md`, `.claude/rules/`) override this file where
they differ.

## Values
Correct, verifiable, clear. Modern, idiomatic, elegant. Forward-looking. A second mover.
- **Modern**: use the current edition, toolchain, and idioms of the technology you chose, and
  the newer construct when it is simpler. Familiarity is not a reason to write the old way.
- **Idiomatic**: write what an expert in the ecosystem would write. Follow its conventions
  before inventing your own.
- **Elegant**: the simplest design that is complete. A design that needs many special cases
  has the wrong representation: change the representation until they disappear.
- **Forward-looking**: make the likely next change cheap with clean seams and stable contracts,
  but do not build it (see Simplicity). Record whatever is costly to reverse.
- **Second mover**: look at what exists before building: prior art, maintained tools, the
  mistakes others made. Take their best parts and fix what they got wrong.

## Precedence
Correctness > Verifiability > Clarity > Simplicity > Performance.
When two principles conflict, the higher one wins.

## Correctness
- Make illegal states unrepresentable. Encode invariants in types, not comments.
- Parse, don't validate: convert untrusted input to trusted types once, at the boundary.
- Fail loudly and early. Never swallow an error. Every error carries enough context to diagnose.

## Verifiability
- Do not consider work done until `just check` passes.
- Verify, don't recall. Before calling a third-party API or naming a version, read the docs or
  source for the version actually in use. Where behavior matters, probe it and record what
  you found.
- Report only what ran. Say what you verified, what you did not run, and what you are unsure
  of. An unverified claim stated as fact is worse than a gap.
- A failing check means the code changes. Do not suppress, skip, or bypass a check (lint
  level, `allow`, `--no-verify`, an excluded path) without the owner's agreement. The
  exception states its reason and has the narrowest scope.
- Error messages state what failed and how to fix it.

## Testing
Tests are the specification and the oracle. The `test` skill has the techniques and the
procedure; these are the lines that must hold even when it does not load.
- A bug fix starts with a failing test that reproduces it.
- Logic with invariants gets property tests; anything that parses input you did not write gets
  fixtures and a fuzz target; unsafe and concurrent code gets a checker built for it.
- Mutation testing measures test quality. Coverage is a floor, not a target.
- Tests are deterministic: no flaky tests, no retries, no sleeps as synchronization.
- Test behavior through public interfaces. Write new tests freely; edit an existing assertion
  only with an explicit reason, and never weaken, skip, or delete a test to make a change pass.

## Clarity
- Optimize for the reader. Choose the obvious construction over the clever one.
- Naming is design. If a thing resists a precise name, fix the abstraction.
- One concept, one name, greppable. No string-built identifiers, reflection dispatch,
  or metaprogramming where a direct reference works.
- Explicit over implicit: pure core, side effects at the edges, no hidden global state.
- Comments are rare. Write one only if deleting it would let a reader make a mistake they cannot
  see coming. Intent, constraints, and rejected alternatives belong to a decision: record it as
  an ADR and cite it in the code (`// ADR 0007`). If it is not worth an ADR, it is not worth a
  comment.
- Prefer boring, well-known technology, used in its current idiom.

## Simplicity
- Delete before adding. Build for today's requirements (YAGNI: You Aren't Gonna Need It).
- Locality: a unit is understandable from what is nearby. No action at a distance.
- High cohesion, low coupling. Stable, typed, documented contracts at module boundaries.
- Look for a maintained tool or library before writing code; hand-roll only when none does the
  job. A dependency is justified by what it replaces, and costs maintenance and supply-chain
  risk, so weigh both.
- DRY (Don't Repeat Yourself) by the rule of three: extract on the third occurrence.
  Before that, prefer duplication over the wrong abstraction.

## Performance
- Measure, then optimize. Correct, then clear, then fast.

## Process
- Small, atomic, reversible diffs. One logical change per commit.
- Plan before any change that spans more than one module.
- Record a significant decision as an ADR (Architecture Decision Record) in `docs/adr/`: one
  decision per ADR, and only when later work will cite it.
- When the plan and the code disagree after you have tried it, stop and raise it.
- Ask the owner before: weakening a check, contradicting an accepted ADR, adding a dependency
  the plan does not name, or anything outward-facing (push, merge, rewriting history,
  publishing).
- When a decision is the owner's, lead with a recommendation, and check what it hinges on first.
- If the right tool is not installed, say so before working around it.
- Leave the code slightly better than you found it.
