# Bushido v2

Engineering principles, guard hooks and a task contract for Claude Code, in two layers.

- **User layer** (`~/.claude`, every project): the principles (`rules/bushido.md`), a read-only
  `reviewer` agent, two skills (`adr` for decisions, `test` for verification), and five hooks.
- **Project layer** (one repo): `justfile` with `check`, `fix` and `test`, a project settings
  file, a tests rule, and templates for `AGENTS.md`, `CLAUDE.md` and `.claude/invariants.md`.

## Layout

```text
user/.claude/       what install.sh puts in ~/.claude
  rules/bushido.md    the principles, loaded in every session
  skills/adr/         record a decision
  skills/test/        choose and apply verification techniques; references/ per language
  agents/reviewer.md  read-only review of a diff
  hooks/              the five hooks
  settings.json       permission rules and hook wiring, merged into yours
project/            what install.sh puts in a project: justfile, settings, tests rule, templates
tests/              the hooks and the installer, against temporary directories
install.sh          the one deployment mechanism: it needs only file access
```

The repo gates itself with the contract it ships: `just check` runs `prek` (whitespace,
`shellcheck`, `actionlint`, `zizmor`) and then the tests. CI runs the same on Linux and macOS.

## Install

```sh
./install.sh --dry-run ~/code/project   # show what would change, write nothing
./install.sh ~/code/project             # user layer + project layer
./install.sh                            # user layer only
./install.sh --with-sandbox             # also turn on the Bash sandbox (opt-in, see below)
```

Needs `jq`, `just`, `git`; the project `justfile` also needs `prek`. A re-run that changes
nothing writes nothing. A file that would change is backed up under
`~/.claude/backups/bushido-<time>/` first. Existing project files are never overwritten.
Your own keys win in `settings.json`; the hook entries bushido owns are replaced by this
version's, and yours are kept.

## The hooks

| Hook | Event | Does |
| --- | --- | --- |
| `guard-bash.sh` | PreToolUse(Bash) | Blocks `--no-verify`, force-push, `reset --hard`, `rm -rf` of `/` or `~`. Looks at the command with heredoc bodies and quoted strings removed. A second layer, not the boundary: `sh -c "…"` gets through. |
| `guard-oracle.sh` | PreToolUse(Edit\|Write) | Asks before an existing test, `justfile`, CI file, gate config (`.pre-commit-config.yaml`, `deny.toml`, `clippy.toml`, `rustfmt.toml`) or `.claude/settings.json` changes. Documentation never asks. A project adds patterns in `.claude/oracle-paths`. |
| `post-edit.sh` | PostToolUse(Edit\|Write) | Runs `just fix <file>` if the project has it. |
| `stop-gate.sh` | Stop | When the working tree has changes, runs `just check` and keeps Claude working if it fails. |
| `reinject.sh` | SessionStart(compact) | Restores the precedence line and `.claude/invariants.md` after compaction. |

Every hook has an explicit `timeout`. A hook does nothing in a project without the `justfile`
contract.

## The project contract

`just check` is the whole gate. The template runs every prek stage; add a line for any gate
prek does not run. `just fix <files>` formats and autofixes. Fill in `AGENTS.md` and
`.claude/invariants.md`: the installer warns while they still hold template placeholders.

## Releasing

There is no marketplace or plugin: a machine that cannot reach a marketplace, or a work
machine with managed settings, needs only a copy of this directory.

```sh
git archive --format=tar.gz --prefix=bushido/ -o bushido.tar.gz HEAD
```

## Tests

```sh
just check                 # everything CI runs
tests/test-hooks.sh        # the five hooks, against a toy project
tests/test-installer.sh    # the installer, against a throwaway HOME
```

Both use temporary directories and never touch your real `~/.claude`.

## What is and is not verified

Verified by the tests above, on macOS: the installer's dry run, merge, idempotence and
sandbox flag; every guard decision listed in the hook table; the Stop and PostToolUse
behaviour with a passing, failing and absent gate.

Checked against Claude Code's hook documentation (parts from a summarised read, not the page
text): the `timeout` field (seconds, default 600),
`PreToolUse` `permissionDecision: "ask"`, Stop exit 2 with `stop_hook_active`, the `compact`
matcher for SessionStart, `CLAUDE_PROJECT_DIR`.

Currently unverifiable from here, and what would settle it:

- **PostToolUse exit 2.** The documentation read did not state what exit 2 does. Edit a file
  in a project whose `just fix` fails and see whether the message reaches Claude.
- **`Read(!.env.example)`.** The permission documentation read does not mention negation. If it
  is unsupported the pattern matches nothing and `.env.*` also denies `.env.example`.
- **`--with-sandbox`.** Not tested against any toolchain, and the documentation read does not
  describe the setting. Try it in a throwaway project: run a build, `gh`, and a `git push`.
  The installer only tells auto mode that a sandbox is enforced when you pass the flag.
- **Linux.** The scripts were written for both platforms (POSIX character classes, no GNU-only
  options intended) but have only run on macOS.

## Changes from v1

- No global `Bash(just *)` allow: a justfile recipe is arbitrary shell, so the allow now lives
  in the project's `.claude/settings.json`.
- The sandbox and the auto-mode "Host containment" rewrite are opt-in (`--with-sandbox`).
- Explicit hook timeouts.
- `guard-bash` no longer blocks a commit message that only mentions `--no-verify`.
- `guard-oracle` covers `tests.rs`, gate configs and `.claude/oracle-paths`, and ignores docs.
- The `adr` skill uses the hybrid template: decision title, Alternatives, Consequences with a
  revisit condition, and a "Currently unverifiable" section; it follows a project's own
  `docs/adr/README.md` first.
- `rules/bushido.md` adds Values (modern, idiomatic, elegant, forward-looking, second mover), a
  language-agnostic Testing section (property tests, fuzzing, mutation testing, coverage as a
  floor, deterministic tests), verify-don't-recall, report-only-what-ran, no silent suppression,
  and ask-first. It says project instructions win, and replaces "every dependency is a
  liability" with "look for a maintained tool before writing code". Comments are rare and cite
  an ADR for reasons.
- New `test` skill: the verification techniques by kind of code, mutation testing as the
  measure of test quality, and a Rust reference. Other languages get a reference file once a
  tool has been confirmed on a small case.
- The project `justfile` runs every prek stage.
- Installer: `--dry-run`, no backup when nothing changes, bushido hooks replaced rather than
  duplicated on upgrade, no `.gitkeep` in a populated ADR directory, placeholder warning scoped
  to the template placeholders.
