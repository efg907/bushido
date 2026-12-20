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
- Small, atomic, reversible diffs: one task per pull request.
- Follow the issue: build what the task's issue and its parent specify. The plan lives in issues, never in a file. Add no feature, abstraction or dependency they do not ask for.
- When the code proves the plan wrong, stop and raise it.
- Leave the tree green. Sessions end without warning: a passing tree and an honest issue are how the next session picks up.
- Ask the owner first before adding a dependency the plan does not name, copying or translating code from another project, or rewriting published history.
- When a decision is the owner's, find what it hinges on, then lead with a recommendation.
- If the right tool is not installed, say so; never silently work around it.

## Work and landing
- Planned work is GitHub issues: a parent issue holds a feature's design, and each task is a sub-issue, ordered by "blocked by". The next piece of work is an open task with no open blocker. `/bushido:plan` writes them. A fix, chore or docs change nobody planned needs no issue.
- One task, one branch, one worktree, one pull request. Name the branch for its issue (`42-path-formats`) and close the issue from the description (`Closes #42`).
- The main checkout stays on the main branch, clean. bushido's worktree hook fast-forwards it, then cuts each task's worktree beside it. Start the task's session inside its worktree, and remove the worktree once its pull request merges.
- Nothing is pushed to the main branch. Every change lands as a squash-merged pull request, so history is linear and each commit on the main branch is one task. Every commit is signed: GitHub signs the squash commit, but its signed-commits rule also checks the branch's commits.
- The pull request title is the commit's subject, so it follows Conventional Commits: `type(scope): description`, lowercase, imperative, unpunctuated, at most 72 columns. Choose the type by effect: `feat` adds behavior, `fix` corrects it, `revert` undoes a change, and the rest change no behavior. Mark a change that breaks what users rely on with `!` and a `BREAKING CHANGE:` footer; no check can tell.
- The description is the commit's body and the record of the decision: why the change was made and what it ruled out. Branch commits are folded away by the squash, so their messages are free.
- `/bushido:init` sets this up in a repository: a GitHub ruleset, squash-only merges, and a check on the title.

## Project instructions
Every session reads `AGENTS.md`, so it stays short. A rule earns a place only if it is non-obvious (someone who knows the code would still get it wrong), has come up more than once, and is specific enough to act on. Rules are traps, not maps: layout and data flow belong in the code's own documentation. Propose a new rule in your report; the owner decides.
