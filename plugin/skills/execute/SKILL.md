---
name: execute
description: Build an unblocked feature plan labeled `ready`, one Sonnet session per Task as each unblocks, through to merged pull requests.
argument-hint: [Feature issue number]
model: opus
disable-model-invocation: true
---

Execute the plan in Feature issue $ARGUMENTS.

You coordinate; the task sessions write the code. GitHub holds all the state, so running this again resumes where it stopped.

## 1. Check that it is ready
Run `${CLAUDE_SKILL_DIR}/../plan/check.sh <feature>`. Start nothing unless it passes and lists only this Feature, as ready. Otherwise show the owner what it printed and what comes first: for the first Feature listed, `/bushido:execute` if it is ready and `/bushido:plan` if not.

### Before the first Task
A plan can be written before its blockers are built, so check it against what they became. Skip this only when a Task here already has a session or a pull request, since the build has then begun. Run `git fetch origin` and read `origin/main`, not the checkout. Take each Feature in `gh issue view <feature> --json blockedBy`, and any other the plan names as providing a contract, and compare what this plan expects of it with what its Tasks' merged pull requests built: does each contract hold, and is any Task here already done or no longer a fit? Settle each difference as section 4 does: correct a fact yourself, and take a change to the scope, design or contracts to the owner before starting anything. Tell the owner what you checked and what you corrected.

## 2. Start every unblocked Task
Start a Task when it is open with no open blocker, neither it nor its Feature is labeled `human`, and it has no session or open pull request yet. A Bug under the Feature counts as a Task. For an open pull request whose session is gone, start a session that finishes it.

Never start a `human` Task. Once it is unblocked, tell the owner it is theirs to do and what waits on it.

Run `git fetch origin`, so the new worktrees start from the current main branch. Then give each such Task its own session with `mcp__ccd_session__start_session`: model `claude-sonnet-5-6`, its own worktree, on a branch named for the issue. A subagent is no substitute: the principles and the `just check` gate load only in a session. Without that tool, stop and say that this skill needs the Claude desktop app.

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
