# bushido

A personal Claude Code plugin: engineering principles, a `just`-based gate and a guard on the test oracle. Its only user is its owner, so nothing here is a public interface.

## Commands
- `just check`: the full gate. prek (whitespace, JSON/YAML/TOML, shellcheck, actionlint, zizmor), then `tests/hooks.sh`. Done means it passes.
- `just fix <files>`: format and autofix the given files.
- `just test`: the hook tests.
- `just probe`: a live `claude -p` with the plugin loaded. It calls the model.
- `just protect`: apply the GitHub ruleset and merge settings to this repository.

## Layout
- `plugin/hooks/`: the four hooks and `hooks.json`. `lib.sh` holds what they share.
- `plugin/principles.md`: injected at every session start, compaction included. It must stay under 10,000 characters.
- `plugin/skills/init/github/`: the ruleset, `protect.sh`, the pull request title check and `committed.toml`, shared by this repository and every project `init` sets up. `tests/hooks.sh` checks that this repository's copies match.
- `plugin/sessions.md`: how `execute` and `exterminate` start Sonnet sessions, follow them and record what they raise. Claude Code fills in `${CLAUDE_SKILL_DIR}` only in a `SKILL.md`, so this file names paths relative to itself.
- `plugin/skills/`: `masterplan` (find missing Features, file them and new intentions as stubs, and plan every Feature, blockers first, one Opus session each), `plan` (design a feature once its blockers are planned, split it into tasks and label it `ready`), `execute` (build an approved, unblocked plan, one Sonnet session per Task), `exterminate` (fix the open Bugs, one Sonnet session each), `task` (take one task from its issue to a merged pull request), `graph` (draw the open Features and what blocks them), `test` (verification techniques), `rust` (writing Rust) and `init` (set up the contract in a project).
- `plugin/skills/plan/check.sh`: checks a Feature and its predecessors on GitHub against the blocking rules in `principles.md`. `masterplan`, `plan` and `execute` all run it.
- `plugin/skills/task/sync.sh`: fast-forwards the main checkout. `task`, `execute`, `exterminate`, `plan` and `masterplan` all run it.
- `plugin/skills/graph/`: `graph.sh` reads the Features from GitHub and puts them in `page.html`, which draws them; `details.sh` reads one Feature's description and Tasks when the page opens them; `links.jq` works out the links for both; `serve.py` serves the page and redraws it on every load. `tests/hooks.sh` covers the scripts; the drawing, its reload and the details are checked by looking at them.
- `tests/hooks.sh`: the behavior specification of the hooks and scripts. Treat it as the oracle.
- `.claude-plugin/marketplace.json`: the local marketplace this machine installs from.

## Invariants
- Nothing here duplicates what Claude Code already does: permissions, sandbox, auto mode, `/code-review`, `/init`, reloading `CLAUDE.md` after compaction.
- Every hook fails closed: bad input, a missing `jq` or `just`, a justfile that doesn't parse, or any unplanned failure exits 2 with the fix (`lib.sh`'s `die` and its `ERR` trap). Enforced by `tests/hooks.sh`.
- `tests/hooks.sh` never touches the machine running it: every case gets a temporary HOME, git repository and git config, and it unsets the `GIT_DIR`-style variables a git hook exports, so its pre-push run cannot reach this repository. `tests/probe.sh` is the opt-in exception: it uses your `claude` login and calls the model.
- The hooks run on macOS's `/bin/bash` 3.2: no `mapfile`, associative arrays or `${var,,}`. Enforced by `tests/hooks.sh`, which runs every hook under `/bin/bash`, but only on a Mac: CI is Linux, so the pre-push hook and the stop gate are what check it.

## Conventions
- Nothing is pushed to `main`: a GitHub ruleset refuses it. Work in a worktree on a branch, open a pull request with a Conventional Commit title, and squash-merge it once CI and the title check pass. `just protect` re-applies the ruleset and merge settings.
- Write each Markdown paragraph or list item on one line.

## Gotchas
- `prek run --all-files` skips untracked files: `git add -N` a new file before `just check`.
- The plugin loads from this directory, so an edit here reaches every session at its next start or on `/reload-plugins`.
