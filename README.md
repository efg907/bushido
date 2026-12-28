# bushido

A personal Claude Code plugin for writing better code through discipline. It holds only what Claude Code does not already do:

- **Principles** (`plugin/principles.md`), injected at every session start and after compaction.
- **A gate**: each project's `just check` runs before Claude stops, and `just fix <file>` runs after each edit.
- **An oracle guard**: an edit that weakens a test, or any change to a gate file, asks first. Adding tests never asks.
- **Nine skills**: `/bushido:masterplan` (find the features the project is missing, file the ones you accept and your own intentions as stubs, then plan every feature in the Claude desktop app, blockers first, one Opus session each), `/bushido:plan` (design a feature on Opus once its blockers are planned, split it into tasks and label it `ready` once you approve), `/bushido:execute` (build an approved, unblocked plan in the Claude desktop app, one Sonnet session per task, through to merged pull requests), `/bushido:exterminate` (fix the open bugs, or those in a scope you name, the same way), `/bushido:task` (take one task from its issue to a squash-merged pull request), `/bushido:graph` (draw the open features and what blocks them, from the GitHub issues), `/bushido:test` (choose and apply verification techniques), `/bushido:rust` (the judgment calls in writing Rust) and `/bushido:init` (set up the `just` contract in a project).

## Install

The hooks need `jq`, `just` and `git`. The `fix` and `check` recipes that `/bushido:init` writes, and this repository's own gate, also need `prek` (`brew install jq just prek`).

```sh
claude plugin marketplace add ~/code/bushido
claude plugin install bushido@bushido
```

The plugin loads from this directory, so an edit here reaches every session at its next start, or at once with `/reload-plugins`.

## The feature graph

`/bushido:graph` serves the graph for as long as its Claude session runs. To keep it open without one, link the server into your `PATH` once, then run `feature-graph` in a clone of any project. It needs `gh`, `jq` and Python 3.

```sh
ln -s ~/code/bushido/plugin/skills/graph/serve.py ~/.local/bin/feature-graph
```

Each project keeps its own address, and every load of the page reads GitHub again. A task counts as done when its issue is closed.

## The hooks

| Hook | Event | Does |
| --- | --- | --- |
| `session-start` | SessionStart | Prints the principles into Claude's context. |
| `guard-oracle` | PreToolUse(Edit\|Write) | In a test (a test file, anything under a `tests/`, `test/`, `spec/` or `__tests__/` directory, fixtures included, or a `.rs` file from `#[cfg(test)]` on, or a path matching a line of the project's `.claude/oracle-paths`), asks before an edit removes or changes a line or adds a skip, `cfg` or focus marker. Asks before any change to a gate file: the `justfile`, a CI workflow, the prek, cargo-deny, clippy, rustfmt or cargo-mutants config, `.claude/settings*.json` or `.claude/oracle-paths`. Markdown never asks. `.claude/oracle-paths` holds one POSIX extended regular expression per line, matched ignoring case against the path from the project root; `#` starts a comment line, and `\d` is not ERE (use `[[:digit:]]`). |
| `post-edit` | PostToolUse(Edit\|Write) | Runs `just fix <file>` on a file in the project and sends a failure back to Claude. |
| `stop-gate` | Stop | Runs `just check` and keeps Claude working until it passes, or until Claude Code ends the turn after [8 blocks in a row](https://code.claude.com/docs/en/hooks). In a git repository it skips a tree whose content already passed, and a clean checkout of a commit that origin's default branch already holds. Outside one it runs on every stop. A tree that failed and hasn't changed lets Claude stop, with a message saying the gate is still red. |

A project without a justfile gets no gate. A project with one on a machine without `just` is refused with the fix. So is a justfile that doesn't parse, a machine without `jq`, and any failure a hook did not plan for.

Known gaps, accepted:
- `guard-oracle` is a speed bump, not a boundary: a Bash `sed` or `cat >` gets past it. It compares trimmed lines, so dedenting a Python assertion out of its test is free. An edit that cuts through the middle of `#[cfg(test)]` is not seen. Fixtures outside the test directories above, such as Go's `testdata/`, are guarded only when `.claude/oracle-paths` lists them.
- Only `/bushido:task` runs a project's `setup-worktree` recipe, so a worktree made for anything else starts without it.
- `stop-gate` hashes the files git would track, so a change only to a gitignored file that `just check` reads (`.env`, generated config) does not re-run it.

## Landing changes

Changes reach `main` only as squash-merged pull requests whose title follows [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/). A GitHub ruleset refuses direct and force pushes, and requires passing checks, linear history and signed commits. GitHub signs each squash commit, and the rule also checks the branch's own commits, so those must be signed too. `/bushido:init` sets up the same in a project, from `plugin/skills/init/github/`.

## Tests

```sh
just check   # everything CI runs
just probe   # live: a real claude -p with the plugin loaded
```
