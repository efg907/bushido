---
name: promote
description: Move a rule, skill, hook or script that has proved itself in one environment's layer into the bushido core, which is public and shared by all of them. With nothing named, find what is ready to move and what the core already says. Follow it only from a layer's `promote` skill, or when the owner asks to promote something.
argument-hint: "[rule, skill, hook or script]"
user-invocable: false
---

Promote: $ARGUMENTS

A promotion is a move, never a copy: it ends with the layer's version deleted. The core is public, so nothing private may reach it, in the change or in the words around it.

## With nothing named

Compare this environment's layer, its global `CLAUDE.md` and its memory with the core's `rules.md` and skills. Show the owner two short lists, then stop:

- what the core already says, to delete from the layer;
- at most three things that look ready to promote, each with the evidence for step 1.

## 1. Admit it

It must pass all three. Otherwise say which it fails, and leave it in the layer.

- It has helped at least twice, and you can name both times, or it guards against something that cannot be undone.
- It would be right in every environment, not only this one.
- It still makes sense with the tracker, the host and the employer taken out.

## 2. Restate it

Work in a new worktree of the core's repository, cut from its main branch, and follow that repository's `AGENTS.md`. The core is the plugin folder two levels above this skill; `git -C "${CLAUDE_SKILL_DIR}" rev-parse --show-toplevel` finds the repository.

- Put it at the path it had in its layer: a rule in `rules.md`, under the heading it fits; a skill in `skills/`; a hook in `hooks/`.
- Say it in the core's words. Fold it into a rule that already covers part of it, rather than adding a second.
- If a hook, a lint or a test can enforce it, promote that and not a sentence.

## 3. Check it for private words

Commit, write the title and description you mean to publish to a file outside the worktree, and run, in the worktree:

`${CLAUDE_SKILL_DIR}/private.sh <main branch> <that file>`

It searches the change, its commits, the branch name and that file for the words in `~/.config/bushido/private-words`. Fix every hit. If the branch is already committed with one, make a new branch: a later commit does not remove it from the history. The script knows only the words on the list, so read the text yourself too, for anything that would tell a stranger where it came from.

## 4. Land it

Show the owner the final text and the evidence from step 1. On their yes, land it the way the repository's `AGENTS.md` says.

## 5. Delete the layer's version

Once it has landed and the core here is up to date, delete the version in the layer, and in the global `CLAUDE.md` or memory if it was there. Until then, leave it.
