# bushido

A personal set of Claude Code plugins for writing better code through discipline: a core that holds in every environment, and a layer on top for how one environment plans and lands work. It holds only what Claude Code does not already do.

| Plugin | Folder | Holds |
| --- | --- | --- |
| `bushido-core` | `core/` | Principles, the gate, the oracle guard, and the skills any project can use |
| `bushido` | `personal/` | The layer for personal projects: features planned as GitHub issues, built by parallel sessions, landed by squash merge |

**A layer is always named `bushido`,** and a machine installs one. Another environment keeps its own layer under that name in its own repository, so `/bushido:build` means the right thing everywhere. The core names no tracker, host or way to merge.

## Set up a machine

The plugins are not published anywhere. You clone this repository, and Claude Code loads them from the clone, so keep it where you put it: these steps use `~/code/bushido`.

1. **Install what they need.** The hooks need `jq`, `just`, `git` and the latest Python, the gate needs `prek`, and the personal layer needs `gh` 2.106 or later.

   ```sh
   brew install git jq just prek gh python
   gh auth login
   ```

2. **Clone it.**

   ```sh
   git clone https://github.com/efg907/bushido.git ~/code/bushido
   ```

3. **Tell Claude Code where it is, and install the layer.** The core comes with it.

   ```sh
   claude plugin marketplace add ~/code/bushido
   claude plugin install bushido@bushido
   ```

   The name after `@` is the marketplace, which is this clone.

4. **Check it.** `claude plugin list` shows `bushido@bushido` and `bushido-core@bushido`, both enabled and read from your clone. Then start a new session, since open ones keep what they started with, and type `/bushido`. It works in the terminal and in the desktop app; `masterplan`, `execute` and `exterminate` need the desktop app.

### Set up a project

In a session in the project, run `/bushido:init`. It gives the project a `just check` gate, then, on GitHub, protects its main branch. Until a project has a justfile, the principles, the oracle guard and the skills work there, but nothing is checked when Claude stops.

### Update

```sh
git -C ~/code/bushido pull
claude plugin update bushido@bushido
```

Then start a new session, or run `/reload-plugins` in an open one. The second command matters when a change adds a plugin that the layer needs: without it, the layer stops loading.

### When something is wrong

| You see | Do |
| --- | --- |
| `Dependency "bushido-core@bushido" is not installed` | `claude plugin update bushido@bushido` |
| `/bushido` is not offered | `claude plugin list` shows whether it loaded, and why not. Then start a new session |
| A hook says `jq`, `just` or `python3` is not installed | Install it: the hooks refuse rather than skip a check |
| The clone has moved | `claude plugin marketplace remove bushido`, then step 3 again with the new path |

### Remove it

```sh
claude plugin uninstall bushido@bushido
claude plugin uninstall bushido-core@bushido
claude plugin marketplace remove bushido
```

## The core

- **Principles** (`core/rules.md`), injected at every session start and after compaction.
- **A gate**: each project's `just check` runs before Claude stops, and `just fix <file>` runs after each edit.
- **An oracle guard**: an edit that weakens a test, or any change to a gate file, asks first. Adding tests never asks.

It also has skills, which you never type: Claude follows them when the work calls for one, or when a skill in the layer does.

| Core skill | Does |
| --- | --- |
| `design` | Settles a design with the owner before anything is split or built |
| `test` | Chooses and applies verification techniques |
| `rust` | The judgment calls in writing Rust |
| `init` | Sets up the `just` contract in a project |
| `promote` | Moves a lesson from a layer into the core, after checking it for private words |

## The personal layer

| Skill | Does |
| --- | --- |
| `/bushido` | Picks the skill for what you type, or says what to do next |
| `/bushido:masterplan` | Finds the features the project is missing, files the ones you accept and your own intentions as stubs, then plans every feature in the Claude desktop app, blockers first, one Opus session each |
| `/bushido:plan` | Designs a feature on Opus once its blockers are planned, splits it into tasks and labels it `ready` once you approve |
| `/bushido:execute` | Builds an approved, unblocked plan in the Claude desktop app, one Sonnet session per task, through to merged pull requests |
| `/bushido:exterminate` | Fixes the open bugs that belong to no feature, or those of them in a scope you name, the same way |
| `/bushido:build` | Takes one task from its issue to a squash-merged pull request |
| `/bushido:graph` | Draws the open features and what blocks them, from the GitHub issues |
| `/bushido:init` | Sets up a project: its `just check` gate, then its protected main branch on GitHub |
| `/bushido:promote` | Moves a lesson from here into the core |

## A layer for another environment

An environment that plans or lands work differently installs its own layer in place of the personal one.

```text
my-layer/
  .claude-plugin/marketplace.json
  layer/
    .claude-plugin/plugin.json
    rules.md
    hooks/hooks.json
    skills/init/SKILL.md
    skills/promote/SKILL.md
    skills/build/SKILL.md
```

`marketplace.json` names the repository and allows the core to come from this one:

```json
{
  "name": "my-layer",
  "owner": { "name": "Me" },
  "allowCrossMarketplaceDependenciesOn": ["bushido"],
  "plugins": [{ "name": "bushido", "source": "./layer", "description": "My layer" }]
}
```

`plugin.json` asks for the core:

```json
{
  "name": "bushido",
  "description": "My layer",
  "dependencies": [{ "name": "bushido-core", "marketplace": "bushido" }]
}
```

Copy `personal/hooks/hooks.json`, which prints `rules.md` at session start. Give the layer its own `init` and `promote`, which follow the core's, since the core has nothing to type. Then clone this repository as above and, in place of step 3:

```sh
claude plugin marketplace add ~/code/bushido
claude plugin marketplace add ~/code/my-layer
claude plugin install bushido@my-layer
```

## Promoting

`/bushido:promote` needs a list of words that must never reach this public repository, one per line, at `~/.config/bushido/private-words`:

```sh
mkdir -p ~/.config/bushido
$EDITOR ~/.config/bushido/private-words
```

Without it, nothing can be promoted from that machine. Never commit the list here.

## The feature graph

`/bushido:graph` serves the graph for as long as its Claude session runs. To keep it open without one, link the server into a folder on your `PATH` once, then run `feature-graph` in a clone of any project. It needs `gh` and the latest Python.

```sh
ln -sf ~/code/bushido/personal/skills/graph/serve.py ~/.local/bin/feature-graph
```

Each project keeps its own address, and every load of the page reads GitHub again. A task counts as done when its issue is closed.

## The hooks

| Hook | Event | Does |
| --- | --- | --- |
| `session-start` | SessionStart | Prints the principles into Claude's context. |
| `guard-oracle` | PreToolUse(Edit\|Write) | In a test (a test file, anything under a `tests/`, `test/`, `spec/` or `__tests__/` directory, fixtures included, or a `.rs` file from `#[cfg(test)]` on, or a path matching a line of the project's `.claude/oracle-paths`), asks before an edit removes or changes a line or adds a skip, `cfg` or focus marker. Asks before any change to a gate file: the `justfile`, a CI pipeline (GitHub, GitLab, CircleCI or Azure), the prek, cargo-deny, clippy, rustfmt or cargo-mutants config, `.claude/settings*.json` or `.claude/oracle-paths`. Markdown never asks. `.claude/oracle-paths` holds one Python regular expression per line, matched ignoring case against the path from the project root; `#` starts a comment line, and a POSIX class such as `[[:digit:]]` is refused (use `\d`). |
| `post-edit` | PostToolUse(Edit\|Write) | Runs `just fix <file>` on a file in the project and sends a failure back to Claude. |
| `stop-gate` | Stop | Runs `just check` and keeps Claude working until it passes, or until Claude Code ends the turn after [8 blocks in a row](https://code.claude.com/docs/en/hooks). In a git repository it skips a tree whose content already passed, and a clean checkout of a commit that origin's default branch already holds. Outside one it runs on every stop. A tree that failed and hasn't changed lets Claude stop, with a message saying the gate is still red. |

A project without a justfile gets no gate. A project with one on a machine without `just` is refused with the fix. So is a justfile that doesn't parse, a machine without `jq` or Python, and any failure a hook did not plan for.

Known gaps, accepted:

- `guard-oracle` is a speed bump, not a boundary: a Bash `sed` or `cat >` gets past it, and a new file is free, even a `prek.toml` that replaces the gate. It compares trimmed lines, so dedenting a Python assertion out of its test is free. An edit that cuts through the middle of `#[cfg(test)]` is not seen. Fixtures outside the test directories above, such as Go's `testdata/`, are guarded only when `.claude/oracle-paths` lists them.
- Only `/bushido:build` runs a project's `setup-worktree` recipe, so a worktree made for anything else starts without it.
- `stop-gate` hashes the files git would track, so a change only to a gitignored file that `just check` reads (`.env`, generated config) does not re-run it.

## Landing changes

Changes reach `main` only as squash-merged pull requests whose title follows [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/). A GitHub ruleset refuses direct and force pushes, and requires passing checks, linear history and signed commits. GitHub signs each squash commit, and the rule also checks the branch's own commits, so those must be signed too. `/bushido:init` sets up the same in a project, from `personal/skills/init/github/`.

## Tests

```sh
just check   # everything CI runs
just probe   # live: a real claude -p with both plugins loaded
```
