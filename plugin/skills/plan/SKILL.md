---
name: plan
description: Design a feature and split it into tasks that a smaller model can implement from the task alone. Use when asked to plan, design, architect or break down a feature for someone else to build.
argument-hint: [feature]
model: opus
---

Plan: $ARGUMENTS

Planning makes every judgment call; implementation carries them out. Write each task for an implementer, often a smaller model in a fresh session, who has the repository and the task and nothing from this conversation. Whatever the task leaves to judgment, it will guess.

## 1. Design
1. Read the project's `AGENTS.md` and the code the feature touches before deciding anything.
2. Decide the design: the types, the module boundaries, the errors, the public interface. For each plausible alternative, record why it lost.
3. Probe every third-party behavior the design relies on against the locked version: run it in a scratch project or read the source at that version. Record what you ran and what it showed.
4. Ask the owner every question only they can answer now, before any task is written. Planning around an open question spreads it into every task.

## 2. Split
- Separate the kinds of work: pure logic, side effects (I/O, processes, network) and wiring each get their own task once each is big enough to test on its own. A small change keeps them together.
- Order the tasks bottom-up. Each one lands with `just check` passing and its code reachable: from a public entry point, from an existing caller, or, for pure logic, through its public interface and tests, with the task that wires it next in order.
- A task is ready only when everything it calls is on the main branch.
- Split a task whose `How` needs more than one approach, that crosses more than one module boundary beyond adding a type, or that lists more than about ten tests.

## 3. Write each task
Use this form. Every section is required; write "none" rather than leave one out. Point at files and symbols, never line numbers: lines move as earlier tasks land.

```markdown
# <type>: <imperative title>, the Conventional Commit its pull request lands as

## Why
What this task is for in the feature, in one or two sentences, so the small calls get made in its spirit.

## Read first
- `<path>`: what to learn there. At most five.

## Change
- `<path>`: `<symbol>`: what changes.
- Interface: the exact signature of every public item added or changed, errors included.
- Dependencies: `<name>@<version>` with features, or none.
- Existing assertions that change: `<test>` in `<path>`, from what to what, or none.

## How
The approach, decided, in prose: data flow, each edge case and what it does, the traps, and what was probed (`<tool>@<version>` does X, checked by Y). Write code only for the few lines where the obvious version is wrong, and say why. No "consider", "maybe" or "etc.".

## Tests
| Test | Input | Expected |
| --- | --- | --- |
Choose the technique per row from `/bushido:test`: a parser gets fixtures and a fuzz target, logic with an invariant gets a property test.

## Done
- `just check` passes, plus any command that proves this task (a probe, a mutation run on the diff).
- Owed by the owner: steps only they can do, placed so no later task waits on them, or none.

## Stop and ask if
- A change is needed outside `Change`.
- <each condition the plan could not close>
```

## 4. Check, then file
1. Read each task as its implementer would. Could you do it with no question? Does every symbol it names exist (check with `rg`) or come from an earlier task? Apply the split rules again to the written task, and split any that breaks one.
2. Show the owner the design, the alternatives that lost, and the ordered task list. In plan mode this is the plan file.
3. On their yes, file the plan as GitHub issues with `gh` (2.106 or later), in order:
   - The parent: `gh issue create --title "<feature>" --body-file -`, with the design, the probes and the alternatives that lost as its body. This is where the decision lives.
   - Each task, bottom-up: `gh issue create --title "<task title>" --body-file - --parent <parent> --blocked-by <numbers>`, where the body is the task from `## Why` on and `--blocked-by` lists the tasks whose code it calls (left out for none). `gh` prints the new issue's URL; its last path segment is the number later tasks block on.
   - Report each issue's number and title. If a `gh` call fails, stop, and report what was filed and what was not.
4. An implementer starts from `gh issue view <number>` alone, so the issue body is the whole task. Each task lands from its own worktree as one squash-merged pull request: its branch is named `<number>-<slug>`, its title is the task's title, and its description says `Closes #<number>`.
