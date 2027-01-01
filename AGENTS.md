# bushido

Two Claude Code plugins. `core/` (`bushido-core`) holds engineering principles, a `just`-based gate and a guard on the test oracle. `personal/` (`bushido`) is the layer that plans and lands personal projects on GitHub. Their only user is its owner, so nothing here is a public interface.

## Commands

- `just check`: the full gate. prek (whitespace, JSON/YAML/TOML, shellcheck, markdownlint, ruff, ty, actionlint, zizmor), then `tests/hooks.sh`. Done means it passes.
- `just fix <files>`: format and autofix the given files.
- `just test`: the hook tests.
- `just probe`: a live `claude -p` with both plugins loaded. It calls the model.
- `just protect`: apply the GitHub ruleset and merge settings to this repository.

## Layout

- `core/` and `personal/` have the same shape: `rules.md`, `hooks/`, `skills/`. Promoting moves a thing to the same path in `core/`.
- `core/hooks/`: the four hooks and `hooks.json`. `lib.sh` holds what they share. `guard-oracle.sh` only starts `guard_oracle.py`, which decides, and refuses if it cannot run. `personal/hooks/hooks.json` only prints that layer's rules.
- `core/rules.md`, `personal/rules.md`: injected at every session start, compaction included. Each must stay under 10,000 characters. Claude Code promises no order between them, so neither refers to the other as above or below.
- `core/skills/`: `design` (settle a design with the owner), `test` (verification techniques), `rust` (writing Rust), `init` (set up the contract in a project) and `promote` (move a lesson from a layer into the core). `promote/private.sh` refuses a branch that holds a private word.
- `personal/skills/`: `bushido` (pick the skill), `masterplan`, `plan`, `execute`, `exterminate`, `build`, `graph`, `init` and `promote`. The README says what each does.
- `personal/skills/init/github/`: the ruleset, `protect.sh`, the pull request title check and `committed.toml`, shared by this repository and every project `init` sets up. `tests/hooks.sh` checks that this repository's copies match.
- `personal/sessions.md`: how `execute` and `exterminate` start Sonnet sessions, follow them and record what they raise. Claude Code fills in `${CLAUDE_SKILL_DIR}` only in a `SKILL.md`, so this file names paths relative to itself.
- `personal/skills/build/sync.sh`: fast-forwards the main checkout. `build`, `execute`, `exterminate`, `plan` and `masterplan` all run it.
- `personal/skills/graph/`: `features.py` reads the Features and Tasks from GitHub and works out how they block each other. Its `check` holds a Feature and its predecessors to the blocking rules in `personal/rules.md`; `masterplan`, `plan` and `execute` all run it. `page.html` draws the Features, and `serve.py` serves the page and redraws it on every load. `tests/hooks.sh` covers the scripts; the drawing, its reload and the details are checked by looking at them.
- `tests/hooks.sh`: the behavior specification of the hooks and scripts. Treat it as the oracle.
- `.claude-plugin/marketplace.json`: the local marketplace this machine installs from.

## Invariants

- The owner types only `/bushido` and `/bushido:…`. Every core skill is `user-invocable: false`: Claude follows it, by itself or from a layer's skill. Enforced by `tests/hooks.sh`.
- The core names no tracker, host or way to merge, and depends on no layer. Enforced by `tests/hooks.sh`.
- This repository is public. Nothing that identifies another environment goes in it, commit messages and branch names included; `promote/private.sh` checks what is promoted.
- Nothing here duplicates what Claude Code already does: permissions, sandbox, auto mode, `/code-review`, `/init`, reloading `CLAUDE.md` after compaction.
- Every hook fails closed: bad input, a missing `jq`, `just` or Python, a crash in `guard_oracle.py`, a justfile that doesn't parse, or any unplanned failure exits 2 with the fix (`lib.sh`'s `die` and its `ERR` trap). Enforced by `tests/hooks.sh`.
- `tests/hooks.sh` never touches the machine running it: every case gets a temporary HOME, git repository and git config, and it unsets the `GIT_DIR`-style variables a git hook exports, so its pre-push run cannot reach this repository. `tests/probe.sh` is the opt-in exception: it uses your `claude` login and calls the model.
- The hooks run on macOS's `/bin/bash` 3.2: no `mapfile`, associative arrays or `${var,,}`. Enforced by `tests/hooks.sh`, which runs every hook under `/bin/bash`, but only on a Mac: CI is Linux, so the pre-push hook and the stop gate are what check it.

## Conventions

- Nothing is pushed to `main`: a GitHub ruleset refuses it. Work in a worktree on a branch, open a pull request with a Conventional Commit title, and squash-merge it once CI and the title check pass. `just protect` re-applies the ruleset and merge settings.
- Write each Markdown paragraph or list item on one line.

## Gotchas

- `prek run --all-files` skips untracked files: `git add -N` a new file before `just check`.
- The plugins load from this directory, so an edit here reaches every session at its next start or on `/reload-plugins`.
