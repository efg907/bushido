---
name: design
description: Settle a design with the owner before anything is split or built, whatever tracks the work. Use when asked to design, architect or think through a feature or a risky change; a layer's planning and building skills follow it.
argument-hint: [what to design]
user-invocable: false
---

Design: $ARGUMENTS

Design the feature, not the code. A decision belongs here only if another piece of work depends on it, or if it is costly to change later. Leave the rest to whoever builds it.

- Read the project's instructions, its architecture and the code around the change, as they are now on the branch the work will land on.
- Settle the scope, what is out of scope, where the feature fits in the project, and the contracts between its parts. Record the alternatives that lost.
- Make illegal states unrepresentable (MISU). For everything the design stores, sends or passes between parts, list each combination of values it allows that should never happen, and each state a reader would have to infer from several fields. Change the types or the schema until it cannot be written. For each one left, the design says why it stays and names the constraint or test that catches it.
- Change a contract in steps: expand, migrate, contract. Where other code or stored data depends on what changes (a schema, a message, a file format, an API, a name used everywhere), add the new form beside the old, move the callers and the data over, then remove the old form, each step landing on its own. A design that does it in one step says why nothing can still be using the old form.
- Probe an assumption only if being wrong would change the design or how it is split.
- Bring the owner tradeoffs, not homework. Research every open point until you know what it hinges on. Where one answer is clearly right, take it, and tell the owner what you settled and why. Where the options trade one good for another, or the project's instructions reserve the decision for the owner, recommend one and ask.
- Ask in rounds. A round numbers every question that does not hinge on another open one, each with what it trades and your recommendation, worded so that "yes" accepts it. The answers open the next round.

The design is settled when no decision is left open or silently assumed, and the owner confirms it.

## What it must say
Every design answers these four, with "none" written out where that is the answer. A piece it is split into is ready to build only when all four are settled for it.

- **Undecided:** each decision still open, and who makes it.
- **Waits on:** each thing that must land or be answered first, linked to where it is tracked, or naming who was asked.
- **Touches the same code as:** other open work it would collide with, and which goes first.
- **Repositories:** each one it changes, in the order the changes must land.
