---
name: execute
description: Build a feature plan labeled `ready`, one Sonnet session per Task as each unblocks, through to merged pull requests.
argument-hint: [Feature issue number]
model: opus
disable-model-invocation: true
---

Execute the plan in Feature issue $ARGUMENTS.

You coordinate; the task sessions write the code. GitHub holds all the state, so running this again resumes where it stopped.

## 1. Check that it is ready
Read the Feature with `gh issue view <feature> --json state,labels,body,subIssues`. Unless it is open, labeled `ready` and has sub-issues, start nothing, say what is missing and send the owner back to `/bushido:plan`.

## 2. Start every unblocked Task
Start a Task when it is open, every issue in its `blockedBy` is closed, and it has no session or open pull request yet. For an open pull request whose session is gone, start a session that finishes it.

Fast-forward the main checkout, then give each such Task its own session with `mcp__ccd_session__start_session`: model `claude-sonnet-5-6`, its own worktree, on a branch named for the issue. A subagent is no substitute: the principles and the `just check` gate load only in a session. Without that tool, stop and say that this skill needs the Claude desktop app.

The brief gives the Task and Feature numbers, says the owner approved merging this Task's pull request, and asks the session to:
1. Read both issues and implement the Task as specified. If the code proves the plan wrong, stop and report.
2. Run `/code-review` on the diff. Fix what is cheap now and expensive later: bugs, missing tests, and mistakes in anything other code or saved data will come to depend on. List the rest in the pull request.
3. Land it with `/bushido:land`: open the pull request, watch CI, fix what fails and squash-merge once it is green. Leave the worktree for the app to remove.

## 3. Continue as tasks land
When a session reports, check GitHub: the Task is done when its pull request is merged and its issue is closed. Then start whatever that unblocked.

When a session is stuck, answer it if the plan already does. If the plan itself must change, start nothing more, remove the `ready` label, and take the change to the owner.

## 4. Finish
Once every Task is closed, check the feature on the main branch against the Feature's design. Propose any gap to the owner as a new Task; otherwise close the Feature. Report what landed, and offer to archive the sessions.
