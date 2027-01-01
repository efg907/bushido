---
name: masterplan
description: Plan a whole project, or a chosen part of it. Finds the Features nobody has filed yet, files them and the owner's intentions as stubs, then plans every Feature, blockers first, one Opus session each.
argument-hint: "[scope; default: the whole project] [intentions to add]"
model: opus
disable-model-invocation: true
---

Masterplan: $ARGUMENTS

You coordinate; each planning session designs its Feature with the owner. GitHub holds the plans, so running this again resumes where it stopped.

## 0. Set the scope

The scope is the whole project unless the owner names a part of it: Features, a milestone, an area or a theme. It bounds every step below, except that whatever a Feature in scope needs in order to work is in scope too. Anything else they passed is an intention (section 1). State the scope you took in one line. Ask only if what they named could mean different parts of the project.

## 1. Find what is missing

Before any tool call, ask the owner whether they have intentions to add, in their own words and at any size, unless they passed some. They are optional: look for missing Features either way. Don't wait for the answer to start, and don't use a tool that blocks on it:

- Follow `/bushido:graph` to draw the graph and show it.
- Run `${CLAUDE_SKILL_DIR}/../build/sync.sh` so that you read current code, or read `origin/main` if it refuses, and tell the owner why. Read what the project is for and what it already does: its instructions, `README.md`, architecture and code. Then read the Features in scope, open and closed, and the open issues that are not Features, Tasks or Bugs.
- Look for Features nobody has filed: what must exist before a filed Feature can work, what connects Features that are each planned as if alone, and what the project's purpose calls for that neither the code nor an issue covers. Check each against the code and the issues, closed ones included, so that you propose nothing that is built, filed or already turned down.
- Look for faults in what is filed: Features that overlap, a Feature too big to be one, a missing or backwards blocker, and an issue that should be a Feature.

Show the owner the missing Features, numbered, prerequisites first, then connections, then additions. Give each what it delivers, the evidence that it is missing, what it blocks or is blocked by, and whether you recommend it. A few that matter beat a long list, and none is a fine answer. Then list the faults, each with its fix.

End your turn by asking which to file and fix, and again for intentions if they have not answered. File no proposal and change no existing issue without their yes, and start no planning session before they answer.

## 2. File the stubs

File the proposals the owner accepted, and their intentions, broken down into Features. Each Feature delivers something that can be used or seen working once its predecessors have landed, and is small enough to design in one session. Where an open Feature already covers an intention, propose adding it there instead. Ask only when different readings would give different Features.

File each, blockers first: `gh issue create --type Feature --title "<feature>" --body-file - --blocked-by <numbers>`, omitting `--blocked-by` when nothing blocks it, and adding `--milestone` when one clearly fits. A stub's body says what is wanted. For an intention, keep the owner's words where they are specific, with the reasons and limits they gave, and invent neither: planning asks for what is missing. For a proposal, give the evidence the owner accepted. It holds no design, Tasks or `ready` label: those are `/bushido:plan`'s. Block it only on a Feature it clearly builds on, and block a filed Feature on a prerequisite the owner accepted: `gh issue edit <feature> --add-blocked-by <number>`. Planning finds the rest.

Record each proposal the owner turned down for good, so that no later run proposes it again: file it the same way, without blockers, with their reason in its body, then `gh issue close <number> --reason "not planned"`. One they only put off, or did not answer, is not turned down: leave it unfiled.

Show the owner what you filed and what you closed. The open stubs join the scope.

## 3. Start a session for every Feature that can be planned

Plan a Feature in scope when it is open and not `ready`, no Task of it has started, it is not labeled `human`, no session is planning it yet, and `${CLAUDE_SKILL_DIR}/../graph/features.py check <feature>` passes and lists every Feature before it as ready. Its blockers need a plan, not a build. If one of them is outside the scope and not `ready`, it is in scope too (section 0); if it is labeled `human`, tell the owner what waits on it.

Give each its own session with `mcp__ccd_session__start_session`: model `claude-opus-5-6`, no worktree, titled with the Feature's number and name. Start first the ones that the most others wait on. A subagent is no substitute: the owner settles each design in its session. Without that tool, stop and say that this skill needs the Claude desktop app.

The brief gives the Feature's number and tells the session to follow `/bushido:plan <feature>` and settle the design with the owner there. It says that other Features are being planned at the same time, and that if the design needs or collides with another open Feature, the session reports that to you as well. Add nothing the issue or that skill already say.

Then tell the owner which sessions are waiting for them, linking each.

## 4. Fit the plans together

Each session sees only its own Feature; you see them all. When one reports, check GitHub: the Feature is planned when it is `ready` and `features.py check` passes. Settle its conflicts first, since later plans build on it, then start every Feature it lets you plan (section 3).

Compare its design with the others planned or being planned, looking for two that define the same thing differently, change the same contract, or both leave out something each expects of the other.

Take a conflict to the owner with the fix you recommend: block one Feature on the other, or change a design. On their yes, tell the sessions concerned. Changing an approved plan removes its `ready` label first, as `/bushido:plan` says.

If a session filed a new Feature that blocks its target, that Feature joins the scope. `/bushido:plan` starts its session, so don't start a second. If a session is waiting on a Feature that another one is planning, tell it when that Feature is `ready`: nothing else will.

Archive a session with `mcp__ccd_session_mgmt__archive_session` once its Feature is planned and fits the others.

## 5. Finish

Once every Feature in scope is planned or waits on something only the owner can settle, draw the graph again. Report what was filed and planned, and the Features that still wait, each with what it waits on. Building is not part of this skill: start none and hand over no build order.
