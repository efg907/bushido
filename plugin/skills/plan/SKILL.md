---
name: plan
description: Design a feature and split it into tasks, once its predecessors are ready, filed as GitHub issues and labeled `ready` for `/bushido:execute`. Use when asked to plan, design, architect or break down a feature for someone else to build.
argument-hint: [feature or its issue number]
model: opus
---

Plan: $ARGUMENTS

Plan the feature, not the code. A decision belongs here only if another task depends on it. Leave the rest to the implementer, who has the repository, the Task and its Feature issue.

## 1. Make its predecessors ready
If the target has an issue, run `${CLAUDE_SKILL_DIR}/check.sh <feature>`: it lists the target's predecessors, earliest first, and which are ready, or names each blocker that breaks a rule. Agree with the owner how to fix those first. If any predecessor is not ready, start one Opus session for them all with `mcp__ccd_session__start_session`: model `claude-opus-5-6`, no worktree. Its brief lists them in that order and tells it to follow `/bushido:plan` for each, settling the design with the owner there. Design the target once all are ready, since it builds on their contracts.

If the target's design turns up a new predecessor, make that ready the same way before splitting the target.

## 2. Design the feature
- Read the project's instructions, its architecture and the code around the feature.
- Settle the scope, what is out of scope, where the feature fits in the project, and the contracts between its parts. Record the alternatives that lost.
- Draw the boundary so that the feature works once its predecessors have landed, needing nothing from a later one. When it needs only part of another Feature, split that part into a Feature of its own.
- Probe an assumption only if being wrong would change the design or the split.
- Interview the owner in rounds. Look up every fact yourself; the decisions are theirs. A round asks, numbered, every question that does not hinge on another open one, each with your recommendation and worded so that "yes" accepts it. The answers open the next round.

The design is settled when no decision is left open or silently assumed, and the owner confirms it. Split only then.

## 3. Split it into Tasks
Each Task is a vertical slice: a thin, complete path through every layer it needs, never one layer alone, so it can be seen working when it lands. It fits one fresh session and one reviewable pull request, and leaves the main branch working. Refactoring that makes the rest easy comes first, as its own Task. Block a Task on every sibling it builds on or would collide with: unblocked Tasks run in parallel. A Task that needs work from several Features belongs in the latest of them. Together they deliver the whole scope and nothing more.

A change too wide for one slice, such as renaming something the whole codebase uses, goes expand, migrate, contract: add the new form beside the old, move the callers over in batches, then remove the old form. Each step is a Task blocked by the one before, and the batches can run in parallel.

```markdown
## Outcome
What is true once this lands, and what it contributes to the feature.

## Scope
What is in, and what is left out or belongs to another task.

## Fit
What it builds on, and the contracts it must honor or provide.

## Done
The observable behavior that proves it, and the public interface where a test observes it.
```

## 4. File it
Show the owner the design and the ordered Tasks. On their yes, file them with `gh` (2.106 or later):
1. The Feature: `gh issue create --type Feature --title "<feature>" --body-file -`, with the design as its body. If the feature already has an issue, use that one: `gh issue edit <feature> --type Feature --body-file -`, keeping whatever in its body still holds. Block it on each Feature it builds on or would collide with: `--blocked-by <numbers>`, or `--add-blocked-by` for an existing issue.
2. Each Task, in dependency order: `gh issue create --type Task --title "<outcome, in plain words>" --body-file - --parent <feature> --blocked-by <numbers>`, omitting `--blocked-by` when nothing blocks it. Add `--label human` to a Task only a person can do, such as a listening test or a decision that is the owner's, and say why in its body.
3. The `ready` label, once every Task is filed and `check.sh <feature>` passes: `gh issue edit <feature> --add-label ready`.

If the repository lacks a label, create it first: `gh label create ready --description "Planned and approved by the owner"` or `gh label create human --description "Needs a person to do it"`.

To change an approved plan, remove the label first, and restore it only on a new yes. If a call fails, stop and report what was filed; the Feature stays unlabeled.

End by giving the owner the commands to run, one `/bushido:execute <feature>` for each Feature `check.sh` lists, in that order: it refuses a Feature that is still blocked.
