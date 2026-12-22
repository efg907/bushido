---
name: plan
description: Design a feature and split it into tasks, filed as GitHub issues and labeled `ready` for `/bushido:execute`. Use when asked to plan, design, architect or break down a feature for someone else to build.
argument-hint: [feature or its issue number]
model: opus
---

Plan: $ARGUMENTS

Plan the feature, not the code. A decision belongs here only if another task depends on it. Leave the rest to the implementer, who has the repository, the Task and its Feature issue.

## 1. Design the feature
- Read the project's instructions, its architecture and the code around the feature.
- Settle the scope, what is out of scope, where the feature fits in the project, and the contracts between its parts. Record the alternatives that lost.
- Probe an assumption only if being wrong would change the design or the split.
- Ask the owner what only they can answer before splitting.

## 2. Split it into Tasks
Each Task delivers one outcome in one reviewable pull request and leaves the main branch working. Block a Task on every other Task it builds on or would collide with: unblocked Tasks run in parallel. Together they deliver the whole scope and nothing more.

```markdown
## Outcome
What is true once this lands, and what it contributes to the feature.

## Scope
What is in, and what is left out or belongs to another task.

## Fit
What it builds on, and the contracts it must honor or provide.

## Done
The observable behavior that proves it.
```

## 3. File it
Show the owner the design and the ordered Tasks. On their yes, file them with `gh` (2.106 or later):
1. The Feature: `gh issue create --type Feature --title "<feature>" --body-file -`, with the design as its body. If the feature already has an issue, use that one: `gh issue edit <feature> --type Feature --body-file -`, keeping whatever in its body still holds.
2. Each Task, in dependency order: `gh issue create --type Task --title "<outcome, in plain words>" --body-file - --parent <feature> --blocked-by <numbers>`, omitting `--blocked-by` when nothing blocks it.
3. The `ready` label, only once every Task is filed: `gh issue edit <feature> --add-label ready`. If the repository has no such label, create it first: `gh label create ready --description "Planned and approved to build"`.

The label records the owner's yes to this plan. To change a ready plan, remove the label first, and restore it only on a new yes. If a call fails, stop and report what was filed; the plan stays unlabeled.

End by giving the owner the command to run: `/bushido:execute <feature>`.
