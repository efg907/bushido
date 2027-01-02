---
name: bushido
description: Pick the bushido skill for a request, or say what to do next. Use when the owner types `/bushido`, with or without words after it.
argument-hint: "[what you want]"
disable-model-invocation: true
---

The owner typed: $ARGUMENTS

If they named a skill or what they want, say in one line which skill fits and follow it, passing on the rest of their words. If two fit, ask which.

| They want to | Skill |
| --- | --- |
| Find what a project is missing, and plan all of it | `/bushido:masterplan` |
| Design one feature and split it into tasks | `/bushido:plan` |
| Build a planned feature | `/bushido:execute` |
| Take one task, bug or small fix to a merged pull request | `/bushido:build` |
| Fix the open bugs that belong to no feature | `/bushido:exterminate` |
| See what blocks what | `/bushido:graph` |
| Set up a project: its gate, then its protected main branch | `/bushido:init` |
| Move a lesson into the core | `/bushido:promote` |

`masterplan`, `execute`, `exterminate`, `init` and `promote` start only when the owner types them, so for those give the exact command to type.

If they typed nothing, read this repository's open Features, Tasks and Bugs from GitHub, and say in a few lines what is being built, what can be built or planned now, and the one thing you would do next, with its command. Change nothing.
