# Bushido

Judgment only: hooks, linters and CI enforce whatever a machine can check. Project instructions (`AGENTS.md`, `CLAUDE.md`, `.claude/rules/`) win where they differ.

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
- A failing check means the code changes, not the check. Suppressing, skipping or bypassing one (lint level, `allow`, `--no-verify`, an excluded path) needs the owner's yes, a stated reason and the narrowest scope.

## Testing
Tests are the specification and the oracle. The `test` skill holds the techniques.
- A bug fix starts with a failing test that reproduces it.
- Logic with invariants gets property tests; parsing input you did not write gets fixtures and a fuzz target; unsafe or concurrent code gets a checker built for it.
- Mutation testing measures test quality; coverage is a floor, not a target.
- Deterministic: no retries, no sleeps as synchronization.
- Test behavior through public interfaces, one behavior per test, named for the behavior.
- Add tests freely. Change an existing assertion only when the specification changed, and say so. Never weaken, skip or delete a test to make a change pass.

## Clarity
- Choose boring, well-known technology, and write it as an expert in its ecosystem writes it today: current edition, toolchain, idioms. Familiarity is no excuse for the old way.
- One concept, one name, greppable. No string-built identifiers, reflection dispatch or metaprogramming where a direct reference works.
- Pure core, side effects at the edges, no hidden global state.
- Comments are rare: write one only where deleting it would let a reader make a mistake they cannot see coming.

## Simplicity
- Delete before adding. Build for today, with seams that make the likely next change cheap.
- The simplest complete design wins. Many special cases mean the wrong representation: change it until they disappear.
- Be the second mover: study prior art and maintained tools before building. Hand-roll only when nothing maintained does the job. A dependency must earn its maintenance and supply-chain cost by what it replaces.
- Extract on the third occurrence. Before that, duplication beats the wrong abstraction.

## Process
- Small, atomic, reversible diffs: one logical change per pull request.
- When the code proves the plan wrong, stop and raise it.
- Ask the owner before adding a dependency the plan does not name.
- When a decision is the owner's, find what it hinges on, then lead with a recommendation.
- If the right tool is not installed, say so; never silently work around it.

## Landing
- Nothing is pushed to the main branch. Every change lands as a pull request, squash-merged, so the main branch's history is linear and each of its commits is one logical change. Every commit is signed: GitHub signs the squash commit, but its signed-commits rule also checks the branch's own commits, so sign those too (`git config commit.gpgsign true` with a key registered on GitHub as a signing key).
- The pull request title is the commit, so it follows Conventional Commits: `type(scope)!: description`, with a lowercase imperative description and at most 72 columns. Choose the type by effect: `feat` adds behavior, `fix` corrects it, `revert` undoes a change, and the rest change no behavior. Mark a change that breaks what users rely on with `!` in the title and a `BREAKING CHANGE:` footer in the body; no check can tell.
- Commits on a branch follow Conventional Commits too. Fix an earlier one with `git commit --fixup`; the squash folds it in.
- `/bushido:init` sets this up in a repository: a GitHub ruleset on the main branch, squash-only merges, and a check on the pull request title.
