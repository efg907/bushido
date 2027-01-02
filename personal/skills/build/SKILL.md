---
name: build
description: "Take one task from its issue, or an unplanned fix, to a squash-merged pull request: set up the worktree, build, review and land. Use when starting a planned task, committing, pushing, or opening or merging a pull request."
argument-hint: "[Task issue number]"
---

One task is one branch in one worktree, landing as one squash-merged pull request, so each commit on the main branch is one task. For a change nobody planned, skip what concerns the issue.

1. **Set up.** Run `${CLAUDE_SKILL_DIR}/sync.sh`, which fetches and fast-forwards the main checkout. If it refuses, say why in your report and go on: the refusal is the owner's to clear. Work in a worktree cut from the remote's default branch, never in the main checkout. In a new one, if the justfile has a `setup-worktree` recipe, run `just setup-worktree "$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")"` before anything else: it reuses what the main checkout already built.
2. **Build.** Read the Task and its parent Feature, and implement the Task as specified.
   - A Bug is a Task that may have no Feature. Reproduce it on the current main branch first. If it does not reproduce, or its fix needs a decision the issue does not settle, stop and report.
   - Build it test-first, as `/bushido-core:test` says, each test at the interface the Task's Done names.
3. **Review.** Check the diff against the Task's Scope and Done, line by line: build what is missing and remove what nobody asked for. Then run `/code-review` on it. Then settle what you found, here and while building:
   - **A gap in your own change:** a bug it causes, a missing test, a mistake in anything other code or saved data will come to depend on, or a part of the Task, its Feature's design or an invariant that it leaves unmet. Fix it before the merge; it is never a known limit. What another open Task of the Feature covers is not a gap. If the fix is too large for this pull request or needs a decision the issues do not settle, stop before the merge and ask whoever gave you the Task.
   - **An older bug in code this change already touches:** fix it here too, with its own failing test, if the fix is small and needs no decision. Name it in the pull request, and close its issue if it has one.
   - **A flaky test that blocks you:** look for an open issue and pull request on it first. If nobody is fixing it, fix it from this session in a small pull request of its own, closing its issue if it has one. File one only if the repository requires it.
   - **Anything else:** leave it, list it in the pull request, and raise it in your report (step 6).
4. **Open the pull request.** Sign every commit; their messages are free, since the squash folds them away.
   - The title becomes the commit's subject, in Conventional Commits. Choose the type by effect: `feat` adds behavior, `fix` corrects it, `revert` undoes a change, and the rest change no behavior. Mark a change that breaks what users rely on with `!` and a `BREAKING CHANGE:` footer; no check can tell.
   - The description becomes its body: why the change was made and what it ruled out. End it with `Closes #<issue>`, once for each issue it closes.
5. **Land.** Wait for CI in the foreground with `gh pr checks <number> --watch`, so that your turn does not end before the merge. Run it again if it times out, or reports no checks just after the pull request opens. Fix what fails. Squash-merge once it is green, but only if the owner approved merging this pull request; otherwise report that it is ready. After the merge, run `sync.sh` again, then clean up:
   - Leave a worktree the Claude app made, and its branch: the app removes the worktree when the session is archived.
   - Remove one you made yourself, with its local branch, once `git status --porcelain` prints nothing and `HEAD` is the commit that was merged (`gh pr view <number> --json state,headRefOid`). Use `ExitWorktree` if `EnterWorktree` made it, or else `git worktree remove <path>` and `git branch -D <branch>` from the main checkout: git cannot tell that a squashed branch was merged. If either check fails, keep both and say so in your report.
6. **Report.** Raise every bug you found and did not fix, every limit of your own work that step 3 lets you leave, and every problem with this or another issue as written, each with its evidence: the command that shows the bug, or the issue and the code that contradict each other. Whatever the pull request lists as known or left goes here too: once it merges, nobody reads that list again. Do not fix or file these yourself: whoever gave you the Task verifies and records them. If there are none, say so.

A repository without the ruleset and title check gets them from `/bushido:init`.
