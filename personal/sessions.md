# Building issues in parallel sessions

`/bushido:execute` and `/bushido:exterminate` both follow this. Each says which issues are in its run: Tasks, Bugs or both.

You coordinate; the sessions write the code. GitHub holds all the state, so running the skill again resumes where it stopped.

The owner's command approves starting every issue in the run and archiving each session once it is dealt with, so never ask between issues. What this file takes to the owner still goes to them.

## Start every unblocked issue

Start an issue in the run when it is open with no open blocker, neither it nor its Feature is labeled `human`, and it has no session, card or open pull request yet. For an open pull request whose session is gone, start a session that finishes it.

Never start `human` work. Once it is unblocked, tell the owner it is theirs to do and what waits on it.

From the project, run `skills/build/sync.sh`, found beside this file, so that the new worktrees start from the current main branch and the main checkout keeps up. If it refuses, tell the owner why; the worktrees are still current unless it could not fetch. Then give each such issue its own session with `mcp__ccd_session__start_session`: model `claude-sonnet-5-6`, its own worktree, on a branch named for the issue. A subagent is no substitute: the principles and the `just check` gate load only in a session. Without that tool, stop and say that this skill needs the Claude desktop app. When the app or a permission check refuses a start, leave a card for that issue with `start_session` (initiation `own_initiative`), say so in one line, and do not try another way.

The brief gives the issue's number and its Feature's, if it has one, says the owner approved merging this issue's pull request and that of any flaky test fix that blocks it, and tells the session to follow `/bushido:build <issue>`. Add nothing the issues or that skill already say.

## Continue as they land

When a session reports, check GitHub: the issue is done when its pull request is merged and it is closed. Deal with everything the session raised (next section) first, since that can change what comes next, then start whatever is unblocked. If only `human` work and what it blocks remain, report that and stop; the owner runs the skill again once that work is closed.

When a session is stuck, or asks about a gap in its own change, answer it if the issue or its Feature already does. Otherwise take it to the owner with a recommendation. Never tell it to merge with the gap and file a Bug unless the owner chose that.

## Record what the sessions raise

A session may raise a bug, a flaw or limit it left in its own work, or a problem with any issue as written. Read its report and its pull request's description, which may list a limit the report leaves out, and settle every item as soon as the session reports, never at the end of the run. Treat each as a claim until you have verified it yourself: reproduce the bug on the current main branch, or find the conflict in the issues and the code. Record what holds up, in an existing issue if one covers it. An issue covers a bug only if it cannot be closed with the bug still there; a note on a related issue is not a record.

- **A bug,** or a flaw or limit that breaks a Feature's design or an invariant: file it with `gh issue create --type Bug`, giving the reproduction and `Found while building #<issue>`. Where it goes depends on what it breaks, not on what found it:
  - It blocks an issue in the run: give it the same parent, if that issue has one, and block that issue on it.
  - It breaks the design of an open Feature: `--parent <feature>`, so that the Feature cannot close with it open.
  - Otherwise give it no parent, and `--milestone` only when it breaks something that milestone clearly promises. When to fix it is the owner's call.

  A Bug with a parent needs no milestone: it follows its Feature's.
- **An issue that is wrong or out of date on a fact:** correct its body, and tell any session working from it.
- **A plan that must change,** in its scope, design or contracts: remove the `ready` label from the Feature it belongs to and take the change to the owner. Start nothing more under that Feature until they approve it.

Tell the owner what you recorded and where, and name each item you rejected and why. A limit the design accepts is rejected.

Archive a session with `mcp__ccd_session_mgmt__archive_session` once its issue is done and everything it raised or its pull request lists is recorded or rejected, never before: its report exists nowhere else. When the app or a permission check refuses an archive, say that the session can be archived, and go on. When you resume, check each finished session that is not archived for a report you have not dealt with.
