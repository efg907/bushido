---
name: execute
description: Build an unblocked feature plan labeled `ready`, one Sonnet session per Task as each unblocks, through to merged pull requests.
argument-hint: "<Feature issue number>"
model: opus
disable-model-invocation: true
---

Execute: $ARGUMENTS

The run is every open Task under this Feature. A Bug under it counts as a Task.

## 1. Check that it is ready

Run `${CLAUDE_SKILL_DIR}/../graph/features.py check <feature>`. Start nothing unless it passes and lists only this Feature, as ready. Otherwise show the owner what it printed and what comes first: for the first Feature listed, `/bushido:execute` if it is ready and `/bushido:plan` if not.

### Before the first Task

A plan can be written before its blockers are built, so check it against what they became. Skip this only when a Task here already has a session or a pull request, since the build has then begun. Run `git fetch origin` and read `origin/main`, not the checkout. Take each Feature in `gh issue view <feature> --json blockedBy`, and any other the plan names as providing a contract, and compare what this plan expects of it with what its Tasks' merged pull requests built: does each contract hold, and is any Task here already done or no longer a fit? Settle each difference as `${CLAUDE_SKILL_DIR}/../../sessions.md` settles what a session raises: correct a fact yourself, and take a change to the scope, design or contracts to the owner before starting anything. Tell the owner what you checked and what you corrected.

## 2. Build it

Read `${CLAUDE_SKILL_DIR}/../../sessions.md` and follow it for the Tasks in the run. A Bug filed under this Feature along the way joins the run.

## 3. Finish

Once every Task is closed, check the feature on the main branch against its design. Propose any gap to the owner as a new Task; otherwise close the Feature. Report what landed, what was recorded along the way, and which Features that unblocked.
