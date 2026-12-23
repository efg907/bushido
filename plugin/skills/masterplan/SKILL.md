---
name: masterplan
description: Plan a whole backlog, or a chosen part of it. Files the owner's new intentions as Feature stubs, then starts one Opus session per unblocked Feature to plan it.
argument-hint: "[scope: Features, a milestone or a theme; default: every open Feature]"
model: opus
disable-model-invocation: true
---

Plan the backlog. Scope, or every open Feature if empty: $ARGUMENTS

You coordinate; each planning session designs its Feature with the owner. GitHub holds the plans, so running this again resumes where it stopped.

## 1. Ask for intentions while you read the backlog
Before any tool call, ask the owner whether they have intentions to add to the backlog, in their own words and at any size, or none. Don't wait for the answer to start reading, and don't use a tool that blocks on it:
- Follow `/bushido:graph` to draw the graph and show it.
- Read the open Features in scope, and the open issues that are not Features, Tasks or Bugs. Look for Features that overlap or duplicate each other, a Feature too big to be one, a missing or backwards blocker, and an issue that should be a Feature.

Report what is wrong in the backlog, each with the fix you recommend, and the Features you would plan now (section 3). Unless the owner has already answered, end your turn by asking about the intentions again. Start no planning session before they answer. Change an existing issue only on their yes.

## 2. File the intentions as stubs
If the owner has none, go on. Otherwise break what they said into Features. Each delivers something that can be used or seen working once its predecessors have landed, and is small enough to design in one session. Where an open Feature already covers an intention, propose adding it there instead. Ask only when different readings would give different Features.

File each, blockers first: `gh issue create --type Feature --title "<feature>" --body-file - --blocked-by <numbers>`, omitting `--blocked-by` when nothing blocks it, and adding `--milestone` when one clearly fits. A stub's body says what the owner wants, keeping their words where they are specific, and the reasons and limits they gave. Invent neither: planning asks for what is missing. It holds no design, Tasks or `ready` label: those are `/bushido:plan`'s. Block it only on a Feature it clearly builds on; planning finds the rest.

Show the owner what you filed. The stubs join the scope.

## 3. Start a session for every Feature that can be planned
Plan a Feature in scope when it is open and not `ready`, no Task of it has started, it is not labeled `human`, no session is planning it yet, and `${CLAUDE_SKILL_DIR}/../plan/check.sh <feature>` passes and lists only that Feature. A blocked Feature waits until its blockers are built, not just planned: building them can still change what it builds on.

Give each its own session with `mcp__ccd_session__start_session`: model `claude-opus-5-6`, no worktree, titled with the Feature's number and name. Start first the ones that the most others wait on. A subagent is no substitute: the owner settles each design in its session. Without that tool, stop and say that this skill needs the Claude desktop app.

The brief gives the Feature's number and tells the session to follow `/bushido:plan <feature>` and settle the design with the owner there. It says that other Features are being planned at the same time, and that if the design needs or collides with another open Feature, the session reports that to you as well. Add nothing the issue or that skill already say.

Then tell the owner which sessions are waiting for them, linking each.

## 4. Fit the plans together
Each session sees only its own Feature; you see them all. When one reports, check GitHub: the Feature is planned when it is `ready` and `check.sh` passes. Compare its design with the others planned or being planned, looking for two that define the same thing differently, change the same contract, or both leave out something each expects of the other.

Take a conflict to the owner with the fix you recommend: block one Feature on the other, or change a design. On their yes, tell the sessions concerned. Changing an approved plan removes its `ready` label first, as `/bushido:plan` says.

If a session filed a new Feature that blocks its target, that Feature joins the scope. `/bushido:plan` starts its session, so don't start a second. If a session is waiting on a Feature that another one is planning, tell it when that Feature is `ready`: nothing else will.

Archive a session with `mcp__ccd_session_mgmt__archive_session` once its Feature is planned and fits the others.

## 5. Finish
Once every Feature you started is planned, or its session left it unplanned because something must be built first, draw the graph again. Report what was filed and planned, the `/bushido:execute <feature>` commands to run, in an order that respects the blockers, and the Features that still wait, each with what must be built first. Once those are built, the owner runs this again.
