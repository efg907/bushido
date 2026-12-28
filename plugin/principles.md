# Bushido

Judgment only: hooks, linters and CI enforce whatever a machine can check. Project instructions (`AGENTS.md`, `CLAUDE.md`, `.claude/rules/`) win where they differ.

## Precedence
Correctness > Verifiability > Clarity > Simplicity > Performance. When two principles conflict, the higher one wins.

## Correctness
- Make illegal states unrepresentable: encode invariants in types, not comments.
- Parse, don't validate: convert untrusted input to trusted types once, at the boundary.
- Fail loudly and early; never swallow an error. Every error names what failed, carries the context to diagnose it, and says how to fix it.
- Anything persisted or published (a file format, schema, flag, config key) is a contract: version and migrate it, never change it silently.
- Fix the cause, not the symptom. After two failed attempts at one fix, stop and rethink the approach.

## Verifiability
- Verify, don't recall. Before calling a third-party API or naming a version, read the docs or source for the version in use. Where behavior matters, probe it and record the result.
- A failing check means the code changes, not the check. Suppressing, skipping or bypassing one (lint level, `allow`, `--no-verify`, an excluded path) needs the owner's yes, a stated reason and the narrowest scope.

## Testing
Tests are the specification and the oracle. `/bushido:test` picks the technique for the code at hand.
- A bug fix starts with a failing test that reproduces it. Form no theory of the cause until one command you have run fails with the exact symptom reported. If you cannot get one, say what you tried and ask.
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
- Planned work is GitHub issues: a Feature issue holds the design, and each Task is its sub-issue, ordered by "blocked by"; a defect is a Bug. The next piece of work is an open task with no open blocker. `/bushido:plan` writes them and labels an approved Feature `ready`, `/bushido:execute` builds it, `/bushido:exterminate` fixes open Bugs, and `/bushido:task` takes one task to a merged pull request. A fix, chore or docs change nobody planned needs no issue.
- Only Features block Features, only siblings block Tasks, and nothing blocks in a loop, so a Feature starts once the Features that block it, its predecessors, and theirs in turn, are closed. A Bug that blocks a Task becomes its sibling, and one that breaks an open Feature's design goes under that Feature.
- `ready` on a Feature records the owner's yes to its plan. `human` on a Task, or on a whole Feature, marks work only a person can do.
- One task, one branch, one worktree, one small, reversible pull request.
- Follow the issue: build what the task's issue and its parent specify. Add no feature, abstraction or dependency they do not ask for.
- When the code proves the plan wrong, stop and raise it.
- Sessions end without warning: before you stop, the task's issue says what is done and what is left.
- Ask the owner first before adding a dependency the plan does not name, copying or translating code from another project, or rewriting published history.
- When a decision is the owner's, find what it hinges on, then lead with a recommendation.
- If the right tool is not installed, say so; never silently work around it.

## Documentation
Each fact has one home. A second copy drifts.

| Fact | Home |
| --- | --- |
| What the project is, how to install and use it | `README.md` |
| A trap someone who knows the code would still fall into | `AGENTS.md` |
| The module map and the invariants the whole design keeps, each naming the test or type that enforces it | `ARCHITECTURE.md` |
| What an item or module is and how to call it | The code's own doc comments |
| Planned work and its design, with the alternatives that lost | The issue |
| Why a change was made and what it ruled out | The pull request description, which becomes the squash commit's body |
| Why a setting must stay as it is | A comment beside it |

No ADRs, changelog or diagrams nothing checks: the issue and `git log` already hold them. Every session reads `AGENTS.md`, so a rule earns a place there only if it is non-obvious, has come up more than once, and is specific enough to act on. When a mistake recurs, propose a check that catches it (a lint, a type, a test), or a rule only if no machine can. Put it in your report; the owner decides.
