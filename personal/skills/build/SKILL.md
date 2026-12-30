---
name: build
description: "Take one task from its issue, or an unplanned fix, to a squash-merged pull request: set up the worktree, build, review and land. Use when starting a planned task, committing, pushing, or opening or merging a pull request."
argument-hint: "[Task issue number]"
---

One task is one branch in one worktree, landing as one squash-merged pull request, so each commit on the main branch is one task. For a change nobody planned, skip what concerns the issue.

1. **Set up.** Run `${CLAUDE_SKILL_DIR}/sync.sh`, which fetches and fast-forwards the main checkout. If it refuses, say why in your report and go on: the refusal is the owner's to clear. Work in a worktree cut from the remote's default branch, never in the main checkout. In a new one, if the justfile has a `setup-worktree` recipe, run `just setup-worktree "$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")"` before anything else: it reuses what the main checkout already built.
2. **Build.** Read the Task and its parent Feature, and implement the Task as specified. If the code proves the plan wrong, stop and report.
   - A Bug is a Task that may have no Feature. Reproduce it on the current main branch first. If it does not reproduce, or its fix needs a decision the issue does not settle, stop and report.
   - Build behavior test-first, one slice at a time: write one failing test at the interface the Task's Done names, see it fail for the reason you expect, write just enough code to pass it, and repeat. Never write all the tests first: each slice shows what the next test should be. `/bushido-core:test` picks the technique.
   - A refactor adds no behavior, so its existing tests pass unchanged. Docs, configuration and what only a person can verify need no test first.
3. **Review.** Check the diff against the Task's Scope and Done, line by line: build what is missing and remove what nobody asked for. Then run `/code-review` on it. Fix what is cheap now and expensive later: bugs, missing tests, and mistakes in anything other code or saved data will come to depend on. List the rest in the pull request, and raise it in your report (step 6).
4. **Open the pull request.** Sign every commit; their messages are free, since the squash folds them away.
   - The title becomes the commit's subject, in Conventional Commits. Choose the type by effect: `feat` adds behavior, `fix` corrects it, `revert` undoes a change, and the rest change no behavior. Mark a change that breaks what users rely on with `!` and a `BREAKING CHANGE:` footer; no check can tell.
   - The description becomes its body: why the change was made and what it ruled out. End it with `Closes #<issue>`, once for each issue it closes.
5. **Land.** Wait for CI in the foreground with `gh pr checks <number> --watch`, so that your turn does not end before the merge. Run it again if it times out, or reports no checks just after the pull request opens. Fix what fails. Squash-merge once it is green, but only if the owner approved merging this pull request; otherwise report that it is ready. After the merge, run `sync.sh` again, then clean up:
   - Leave a worktree the Claude app made, and its branch: the app removes the worktree when the session is archived.
   - Remove one you made yourself, with its local branch, once `git status --porcelain` prints nothing and `HEAD` is the commit that was merged (`gh pr view <number> --json state,headRefOid`). Use `ExitWorktree` if `EnterWorktree` made it, or else `git worktree remove <path>` and `git branch -D <branch>` from the main checkout: git cannot tell that a squashed branch was merged. If either check fails, keep both and say so in your report.
6. **Report.** Raise every bug you found outside the Task, every flaw or limit you leave in your own work, and every problem with this or another issue as written, each with its evidence: the command that shows the bug, or the issue and the code that contradict each other. Whatever the pull request lists as known or left goes here too: once it merges, nobody reads that list again. Fix and file none of them yourself: whoever gave you the Task verifies and records them. If there are none, say so.

A repository without the ruleset and title check gets them from `/bushido:init`.
