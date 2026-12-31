---
name: exterminate
description: Fix the open Bugs, or those in a chosen scope, one Sonnet session each, through to merged pull requests.
argument-hint: "[scope; default: every open Bug]"
model: opus
disable-model-invocation: true
---

Exterminate: $ARGUMENTS

The run is every open Bug, or only those in the scope the owner names: issue numbers, a Feature, a milestone, an area or a theme. A milestone's Bugs include those whose parent Feature is in it. Running this is the owner's yes to fix each one and merge its pull request, so a Bug needs no `ready` label.

## 1. Choose the order

List them: `gh issue list --type Bug --state open --limit 1000 --json number,title,body,labels,milestone,parent,blockedBy`. Read them all before starting any, since nobody planned them to run side by side. Bugs with one cause go to one session, whose brief names each. Of Bugs whose fixes would touch the same code, start one and hold the others until it lands.

Show the owner the order, what you grouped or held, and what waits on an open blocker outside the scope or on a person. Then start without waiting for an answer.

## 2. Fix them

Read `${CLAUDE_SKILL_DIR}/../../sessions.md` and follow it for the Bugs in the run, with these additions:

- **A Bug that does not reproduce:** check it yourself on the current main branch. If you agree, give the owner the evidence and propose closing it. Close it only on their yes.
- **A Bug whose fix needs a decision** the issue does not settle, such as a change to a design or a contract: take it to the owner with a recommendation, write the answer in the issue, then tell the session. Keep the others going.
- **A Bug found along the way** does not join this run, unless it blocks a Bug in it.

## 3. Finish

Finish once every Bug in the run is closed or waits on the owner. Report what was fixed, what waits and on what, and the Bugs recorded along the way. Close no Feature.
