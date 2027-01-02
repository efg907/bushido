# Bushido, personal layer

How work is planned on GitHub and lands on the main branch. The core's rules hold here too.

## Planning

- Planned work is GitHub issues: a Feature issue holds the design, and each Task is its sub-issue, ordered by "blocked by"; a defect is a Bug. The next piece of work is an open task with no open blocker. `/bushido:plan` writes them and labels an approved Feature `ready`, `/bushido:execute` builds it, `/bushido:exterminate` fixes open Bugs without a parent, and `/bushido:build` takes one task to a merged pull request. A fix, chore or docs change nobody planned needs no issue.
- Only Features block Features, only siblings block Tasks, and nothing blocks in a loop, so a Feature starts once the Features that block it, its predecessors, and theirs in turn, are closed. A Bug that blocks a Task becomes its sibling, and one that breaks an open Feature's design goes under that Feature.
- `ready` on a Feature records the owner's yes to its plan. `human` on a Task, or on a whole Feature, marks work only a person can do.
- One task, one branch, one worktree, one small, reversible pull request.

## Where each fact lives

| Fact | Home |
| --- | --- |
| What the project is, how to install and use it | `README.md` |
| A trap someone who knows the code would still fall into | `AGENTS.md` |
| The module map and the invariants the whole design keeps, each naming the test or type that enforces it | `ARCHITECTURE.md` |
| What an item or module is and how to call it | The code's own doc comments |
| Planned work and its design, with the alternatives that lost | The issue |
| What a session did, and what is left | The issue |
| Why a change was made and what it ruled out | The pull request description, which becomes the squash commit's body |
| Why a setting must stay as it is | A comment beside it |

No ADRs, changelog or diagrams nothing checks: the issue and `git log` already hold them.
