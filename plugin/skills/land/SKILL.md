---
name: land
description: Take a task from its issue to a squash-merged pull request: the worktree, the branch, the title and the description. Use when starting a planned task, committing, pushing, or opening or merging a pull request.
---

Every change lands as one squash-merged pull request onto a protected main branch, so each commit on it is one task and history is linear.

1. **Worktree.** The main checkout stays on the main branch, clean. Create the task's worktree through Claude Code: bushido's worktree hook fast-forwards the main checkout and cuts the worktree beside it. Name it for the issue (`42-path-formats`); the branch takes the same name. Start the task's session inside it.
2. **Commits.** Branch commits are folded away by the squash, so their messages are free. Every one is signed: GitHub's signed-commits rule checks them, not only the squash commit.
3. **Title.** The pull request title is the commit's subject, in Conventional Commits: `type(scope): description`, lowercase, imperative, unpunctuated, at most 72 columns. Choose the type by effect: `feat` adds behavior, `fix` corrects it, `revert` undoes a change, and the rest change no behavior. Mark a change that breaks what users rely on with `!` and a `BREAKING CHANGE:` footer; no check can tell. A planned task's title is its issue's title.
4. **Description.** It becomes the commit's body and is the record of the decision: why the change was made and what it ruled out. End it with `Closes #<issue>`.
5. **Merge.** Squash-merge once CI and the title check pass, then remove the worktree.

A repository without the ruleset and title check gets them from `/bushido:init`.
