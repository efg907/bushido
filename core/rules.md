# Bushido

Judgment only: hooks, linters and CI enforce whatever a machine can check. Project instructions (`AGENTS.md`, `CLAUDE.md`, `.claude/rules/`) win where they differ. A layer adds how this environment plans and lands work.

## Precedence

Correctness > Verifiability > Clarity > Simplicity > Performance. When two principles conflict, the higher one wins.

## Correctness

- Make illegal states unrepresentable (MISU): encode invariants in types, not comments.
- Parse, don't validate: convert untrusted input to trusted types once, at the boundary.
- Fail loudly and early; never swallow an error. Every error names what failed, carries the context to diagnose it, and says how to fix it.
- Anything persisted or published (a file format, schema, flag, config key) is a contract: version and migrate it, never change it silently.
- Fix the cause, not the symptom. After two failed attempts at one fix, stop and rethink the approach.

## Verifiability

- Verify, don't recall. Before calling a third-party API or naming a version, read the docs or source for the version in use. Where behavior matters, probe it and record the result.
- Evidence counts only if it was gathered after the last change.
- Check the live state of anything that can change without you (a review, a build, a deployment, a tracked item) before reporting it.
- A failing check means the code changes, not the check. Suppressing, skipping or bypassing one (lint level, `allow`, `--no-verify`, an excluded path) needs the owner's yes, a stated reason and the narrowest scope.

## Testing

Tests are the specification and the oracle. `/bushido-core:test` picks the technique for the code at hand.

- A bug fix starts with a failing test that reproduces it. Form no theory of the cause until one command you have run fails with the exact symptom reported. If you cannot get one, say what you tried and ask.
- Test behavior through public interfaces, one behavior per test, named for the behavior.
- Add tests freely. Change an existing assertion only when the specification changed, and say so. Never weaken, skip or delete a test to make a change pass.

## Clarity

- Choose boring, well-known technology, and write it as an expert in its ecosystem writes it today: current edition, toolchain, idioms. Familiarity is no excuse for the old way.
- Write Python for its latest release, unless the project or a layer names another.
- One concept, one name, in code and in documents: a second name for the same thing, or one name for two things, gets flagged with the one to keep. Names are greppable: no string-built identifiers, reflection dispatch or metaprogramming where a direct reference works.
- Pure core, side effects at the edges, no hidden global state.
- Comments are rare: write one only where deleting it would let a reader make a mistake they cannot see coming.

## Simplicity

- Delete before adding. Build for today, with seams that make the likely next change cheap.
- The simplest complete design wins. Many special cases mean the wrong representation: change it until they disappear.
- Be the second mover: study prior art and maintained tools before building. Hand-roll only when nothing maintained does the job. A dependency must earn its maintenance and supply-chain cost by what it replaces.
- Extract on the third occurrence. Before that, duplication beats the wrong abstraction.

## Process

- Follow the plan: build what the item and its design specify. Add no feature, abstraction or dependency they do not ask for.
- Reviews are bounded: once most of a round's findings are in the previous round's fixes, stop reviewing and run one end-to-end test aimed at what the change does.
- When the code proves the plan wrong, stop and raise it.
- Sessions end without warning: before you stop, record what is done and what is left where the next session will look.
- Confirm with the owner before anything that cannot be undone, however clear the plan looks. Ask first, too, before adding a dependency the plan does not name, copying or translating code from another project, or rewriting published history.
- When a decision is the owner's, find what it hinges on, then lead with a recommendation.
- When a tool the job needs is missing or the wrong version, stop that part and ask the owner for it at once, with the version and the command that installs it. Never work around it, skip its check, or leave it as a line in the report.
- Answer plainly and briefly, the decision or result first.
- Write American English everywhere, in code, documents and replies: its spelling, its words and its phrasing.

## Documentation

- Each fact has one home. A second copy drifts.
- Never hard-wrap Markdown: a paragraph or list item is one line.
- A document shows only the current state, written as if it had always been so. What changed and why belongs in the history and in your report.
- An instruction file is read by every session, so a rule earns a place there only if it is non-obvious, has come up more than once, and is specific enough to act on.
- When a mistake recurs, propose a check that catches it (a lint, a type, a test), or a rule only if no machine can. Put it in your report; the owner decides. The layer's `promote` skill moves a rule that holds in every environment into this file.
