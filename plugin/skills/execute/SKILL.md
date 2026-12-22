---
name: execute
description: Build a feature plan labeled `ready-for-agent`, along with its predecessors, one Sonnet session per Task as each unblocks, through to merged pull requests.
argument-hint: [Feature issue number]
model: opus
disable-model-invocation: true
---

Execute the plan in Feature issue $ARGUMENTS, together with its predecessors.

You coordinate; the task sessions write the code. GitHub holds all the state, so running this again resumes where it stopped.

## 1. Check that it is ready
Find the target's predecessors (`gh issue view <issue> --json state,labels,body,parent,blockedBy,subIssues`). Start nothing unless all of these hold; otherwise name each issue that failed and point to `/bushido:plan <feature>`:
- The target is open and ready.
- Every predecessor is ready.
- The target and every Feature among the predecessors have sub-issues, and none is labeled `ready-for-human`.

## 2. Start every unblocked Task
The Tasks of the target and its predecessors form one pool, ordered only by the blocks between Tasks. Never hold a Task because its Feature is blocked: two Features can each hold a Task the other needs.

Start a Task when it is open, not labeled `ready-for-human`, every issue in its `blockedBy` is closed, and it has no session or open pull request yet. For an open pull request whose session is gone, start a session that finishes it.

Never start a `ready-for-human` Task. Once it is unblocked, tell the owner it is theirs to do and what waits on it.

Run `git fetch origin`, so the new worktrees start from the current main branch. Then give each such Task its own session with `mcp__ccd_session__start_session`: model `claude-sonnet-5-6`, its own worktree, on a branch named for the issue. A subagent is no substitute: the principles and the `just check` gate load only in a session. Without that tool, stop and say that this skill needs the Claude desktop app.

The brief gives the Task and Feature numbers, says the owner approved merging this Task's pull request, and tells the session to follow `/bushido:task <task>`. Add nothing the issues or that skill already say.

## 3. Continue as tasks land
When a session reports, check GitHub: the Task is done when its pull request is merged and its issue is closed. Then start whatever that unblocked. If only `ready-for-human` Tasks and what they block remain, report that and stop; the owner runs this again once those are closed.

When a session is stuck, answer it if the plan already does. If a Feature's plan must change, start nothing more, remove its `ready-for-agent` label, and take the change to the owner.

## 4. Finish
Once a Feature's Tasks are all closed, check the feature on the main branch against its design. Propose any gap to the owner as a new Task; otherwise close the Feature. Once the target and its predecessors are closed, report what landed, and offer to archive the sessions.
