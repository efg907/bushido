# Bushido

Engineering principles, guard hooks and a task contract for Claude Code, in two layers.

- **User layer** (`~/.claude`, every project): the principles (`rules/bushido.md`), a read-only `reviewer` agent, two skills (`adr` for decisions, `test` for verification), and five hooks.
- **Project layer** (one repo): `justfile` with `check`, `fix` and `test`, a project settings file, a tests rule, and templates for `AGENTS.md`, `CLAUDE.md` and `.claude/invariants.md`.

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

The repo gates itself with the contract it ships: `just check` runs `prek` (whitespace, `shellcheck`, `actionlint`, `zizmor`) and then the tests. CI runs the same on Linux and macOS.

## Install

```sh
./install.sh --dry-run ~/code/project   # show what would change, write nothing
./install.sh ~/code/project             # user layer + project layer
./install.sh                            # user layer only
./install.sh --with-sandbox             # also turn on the Bash sandbox (opt-in, see below)
```

Needs `jq`, `just`, `git`; the project `justfile` also needs `prek`. A re-run that changes nothing writes nothing. A file that would change is backed up under `~/.claude/backups/bushido-<time>/` first. Existing project files are never overwritten. Your own keys win in `settings.json`; the hook entries bushido owns are replaced by this version's, and yours are kept.

## The hooks

| Hook | Event | Does |
| --- | --- | --- |
| `guard-bash.sh` | PreToolUse(Bash) | Blocks `--no-verify`, force-push, `reset --hard`, `rm -rf` of `/` or `~`. Looks at the command with heredoc bodies and quoted strings removed. A second layer, not the boundary: `sh -c "…"` gets through. |
| `guard-oracle.sh` | PreToolUse(Edit\|Write) | Asks before an existing test, `justfile`, CI file, gate config (`.pre-commit-config.yaml`, `deny.toml`, `clippy.toml`, `rustfmt.toml`) or `.claude/settings.json` changes. Documentation never asks. A project adds patterns in `.claude/oracle-paths`. |
| `post-edit.sh` | PostToolUse(Edit\|Write) | Runs `just fix <file>` if the project has it. |
| `stop-gate.sh` | Stop | When the working tree has changes, runs `just check` and keeps Claude working if it fails. |
| `reinject.sh` | SessionStart(compact) | Restores the precedence line and `.claude/invariants.md` after compaction. |

Every hook has an explicit `timeout`. A hook does nothing in a project without the `justfile` contract.

## The project contract

`just check` is the whole gate. The template runs every prek stage; add a line for any gate prek does not run. `just fix <files>` formats and autofixes. Fill in `AGENTS.md` and `.claude/invariants.md`: the installer warns while they still hold template placeholders.

## Decisions

Each hook, the installer's merge, and the sandbox profile are specified by an ADR in [`docs/adr/`](docs/adr/); the code cites it.

## Tests

```sh
just check                 # everything CI runs
tests/test-hooks.sh        # the five hooks, against a toy project
tests/test-installer.sh    # the installer, against a throwaway HOME
tests/test-settings.sh     # invariants of the shipped settings
just probe                 # live: a real claude -p against the hooks and settings (see Verification)
```

The tests use temporary directories and never touch your real `~/.claude`.

## Verification

`just probe` drives a real, authenticated `claude -p` against the hooks and settings: it checks that a failing `just fix` reaches Claude, that `.env.example` stays readable while `.env.*` is denied, and that the `--with-sandbox` profile lets `cargo`, `gh` and `git` work. Set `BUSHIDO_PROBE_SSH_REMOTE` to probe git over SSH. What it cannot settle is in [ADR 0001](docs/adr/0001-the-sandbox-profile-allows-cargo-writes-and-excludes-gh.md).
