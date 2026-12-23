---
name: execute
description: Build an unblocked feature plan labeled `ready`, or fix the open Bugs, one Sonnet session per Task or Bug as each unblocks, through to merged pull requests.
argument-hint: "<Feature issue number> | bugs [scope]"
model: opus
disable-model-invocation: true
---

Execute: $ARGUMENTS

A number is a Feature issue whose plan to build. `bugs` fixes the open Bugs instead: read "Fixing Bugs" at the end first, since it changes the sections before it.

You coordinate; the task sessions write the code. GitHub holds all the state, so running this again resumes where it stopped.

## 1. Check that it is ready
Run `${CLAUDE_SKILL_DIR}/../plan/check.sh <feature>`. Start nothing unless it passes and lists only this Feature, as ready. Otherwise show the owner what it printed and what comes first: for the first Feature listed, `/bushido:execute` if it is ready and `/bushido:plan` if not.

### Before the first Task
A plan can be written before its blockers are built, so check it against what they became. Skip this only when a Task here already has a session or a pull request, since the build has then begun. Run `git fetch origin` and read `origin/main`, not the checkout. Take each Feature in `gh issue view <feature> --json blockedBy`, and any other the plan names as providing a contract, and compare what this plan expects of it with what its Tasks' merged pull requests built: does each contract hold, and is any Task here already done or no longer a fit? Settle each difference as section 4 does: correct a fact yourself, and take a change to the scope, design or contracts to the owner before starting anything. Tell the owner what you checked and what you corrected.

## 2. Start every unblocked Task
Start a Task when it is open with no open blocker, neither it nor its Feature is labeled `human`, and it has no session or open pull request yet. A Bug under the Feature counts as a Task. For an open pull request whose session is gone, start a session that finishes it.

Never start a `human` Task. Once it is unblocked, tell the owner it is theirs to do and what waits on it.

Run `${CLAUDE_SKILL_DIR}/../task/sync.sh`, so that the new worktrees start from the current main branch and the main checkout keeps up. If it refuses, tell the owner why; the worktrees are still current unless it could not fetch. Then give each such Task its own session with `mcp__ccd_session__start_session`: model `claude-sonnet-5-6`, its own worktree, on a branch named for the issue. A subagent is no substitute: the principles and the `just check` gate load only in a session. Without that tool, stop and say that this skill needs the Claude desktop app.

The brief gives the Task and Feature numbers, says the owner approved merging this Task's pull request, and tells the session to follow `/bushido:task <task>`. Add nothing the issues or that skill already say.

## 3. Continue as tasks land
When a session reports, check GitHub: the Task is done when its pull request is merged and its issue is closed. Deal with everything it raised (section 4) first, since that can change what comes next, then start whatever is unblocked. If only `human` Tasks and what they block remain, report that and stop; the owner runs this again once those are closed.

When a session is stuck, answer it if the plan already does.

## 4. Record what the sessions raise
A session may raise a bug, a flaw or limit it left in its own work, or a problem with any issue as written. Read its report and its pull request's description, which may list a limit the report leaves out, and settle every item as soon as the session reports, never at the end of the run. Treat each as a claim until you have verified it yourself: reproduce the bug on the current main branch, or find the conflict in the issues and the code. Record what holds up, in an existing issue if one covers it. An issue covers a bug only if it cannot be closed with the bug still there; a note on a related issue is not a record.

- **A bug,** or a flaw or limit that breaks the Feature's design or an invariant: file it with `gh issue create --type Bug`, giving the reproduction. If it blocks a Task, make it that Task's sibling with `--parent <feature>` and block the Task on it. Otherwise give it no parent: when to fix it is the owner's call.
- **An issue that is wrong or out of date on a fact:** correct its body, and tell any session working from it.
- **A plan that must change,** in its scope, design or contracts: remove the `ready` label from the Feature it belongs to and take the change to the owner. If that is this Feature, start nothing more until they approve it.

Tell the owner what you recorded, and name each item you rejected and why. A limit the design accepts is rejected.

Archive a session with `mcp__ccd_session_mgmt__archive_session` once its Task is done and everything it raised or its pull request lists is recorded or rejected, never before: its report exists nowhere else. When you resume, a finished session that is not archived still has a report to deal with.

## 5. Finish
Once every Task is closed, check the feature on the main branch against its design. Propose any gap to the owner as a new Task; otherwise close the Feature. Report what landed, what was recorded along the way, and which Features that unblocked.

## Fixing Bugs
`/bushido:execute bugs` fixes every open Bug, or only those in the scope that follows it: issue numbers, a Feature, a milestone, an area or a theme. Running it is the owner's yes to fix each one and merge its pull request, so a Bug needs no `ready` label. Sections 2 to 4 apply with each Bug as a Task, and these replace the rest:

- **Instead of section 1,** list them: `gh issue list --type Bug --state open --limit 1000 --json number,title,body,labels,milestone,parent,blockedBy`. Read them all before starting any, since nobody planned them to run side by side. Bugs with one cause go to one session, whose brief names each. Of Bugs whose fixes would touch the same code, start one and hold the others until it lands. Show the owner the order, what you grouped or held, and what waits on an open blocker outside the scope or on a person. Then start without waiting for an answer.
- **A Bug that does not reproduce:** check it yourself on the current main branch. If you agree, give the owner the evidence and propose closing it. Close it only on their yes.
- **A Bug whose fix needs a decision** the issue does not settle, such as a change to a design or a contract: take it to the owner with a recommendation, write the answer in the issue, then tell the session. Keep the others going.
- **A Bug found along the way** is recorded as section 4 says and does not join this run, unless it blocks a Bug in it.
- **Instead of section 5,** finish once every Bug in scope is closed or waits on the owner. Report what was fixed, what waits and on what, and the Bugs recorded along the way. Close no Feature.
