# Bushido

Engineering principles, guard hooks, and a task contract for Claude Code, in two layers.

- **User layer** (`~/.claude`, every project): the principles (`rules/bushido.md`), a read-only `reviewer` agent, two skills (`adr` for decisions, `test` for verification), and five hooks.
- **Project layer** (one repo): `justfile` with `check`, `fix` and `test`, a project settings file, a tests rule, and templates for `AGENTS.md`, `CLAUDE.md` and `.claude/invariants.md`.

## Layout

```text
user/.claude/       what `bushido install` puts in ~/.claude
  rules/bushido.md    the principles, loaded in every session
  skills/adr/         record a decision
  skills/test/        choose and apply verification techniques; references/ per language
  agents/reviewer.md  read-only review of a diff
  settings.json       permission rules, merged into yours
  settings.sandbox.json  the opt-in sandbox profile
project/            what `bushido install <dir>` puts in a project: justfile, settings, tests rule, templates
crates/bushido/    the binary: the five hooks and the installer (ADR 0011)
tests/             live probes and settings invariants; the Rust tests sit beside the code
docs/adr/          the decisions the code cites
```

The repo gates itself with the contract it ships: `just check` runs `prek` (whitespace, `shellcheck`, `actionlint`, `zizmor`), the tests, `cargo fmt --check` and clippy. CI runs it on Linux and macOS.

## Install

Needs a Rust toolchain and `just`; the project `justfile` also needs `prek`.

```sh
cargo install --path crates/bushido
bushido install --dry-run ~/code/project   # show what would change, write nothing
bushido install ~/code/project             # user layer + project layer
bushido install                            # user layer only
bushido install --with-sandbox             # also turn on the Bash sandbox (opt-in, ADR 0001)
```

The shipped files are embedded in the binary. Hooks are registered by absolute path to the binary that ran the install, so reinstall after moving it. A re-run that changes nothing writes nothing. A file that would change is backed up under `~/.claude/backups/bushido-<unix time>/` first. Existing project files are never overwritten. Your own keys win in `settings.json`; the hook entries bushido owns are replaced by this version's, and yours are kept (ADR 0007).

## The hooks

| Hook | Event | Does |
| --- | --- | --- |
| `guard-bash` | PreToolUse(Bash) | Blocks `--no-verify`, force-push, `reset --hard`, `rm -rf` of `/` or `~`. Parses the command and checks each simple command, including those in `$(…)`, `sh -c` and `eval`. A second layer, not the boundary: a value only the shell resolves, such as `rm -rf $DIR`, passes. |
| `guard-oracle` | PreToolUse(Edit\|Write) | Asks before an existing test, `justfile`, CI file, gate config (`.pre-commit-config.yaml`, `deny.toml`, `clippy.toml`, `rustfmt.toml`) or `.claude/settings.json` changes. Documentation never asks. A project adds patterns in `.claude/oracle-paths`. |
| `post-edit` | PostToolUse(Edit\|Write) | Runs `just fix <file>` if the project has it. |
| `stop-gate` | Stop | When the working tree has changes, runs `just check` and keeps Claude working if it fails. |
| `reinject` | SessionStart(compact) | Restores the precedence line and `.claude/invariants.md` after compaction. |

Each runs as `bushido hook <name>`, with an explicit `timeout` (ADR 0009). A hook does nothing in a project without the `justfile` contract.

## The project contract

`just check` is the whole gate. The template runs every prek stage; add a line for any gate prek does not run. `just fix <files>` formats and autofixes. Fill in `AGENTS.md` and `.claude/invariants.md`: the installer warns while they still hold template placeholders.

## Decisions

Each hook, the installer's merge, and the sandbox profile are specified by an ADR in [`docs/adr/`](docs/adr/); the code cites it.

## Tests

```sh
just check      # everything CI runs
just test       # nextest, doctests and the settings invariants
just mutants    # mutation testing of the Rust code (about two minutes)
just fuzz       # fuzz guard-bash for a minute (needs the pinned nightly and cargo-fuzz)
just probe      # live: a real claude -p against the hooks and settings (see Verification)
```

The Rust tests use temporary directories and never touch your real `~/.claude`.

## Verification

`just probe` drives a real, authenticated `claude -p` against the hooks and settings: it checks that a failing `just fix` reaches Claude through the built binary, that `.env.example` stays readable while `.env.*` is denied, and that the `--with-sandbox` profile lets `cargo`, `gh` and `git` work. Set `BUSHIDO_PROBE_SSH_REMOTE` to probe git over SSH. What it cannot settle is in [ADR 0001](docs/adr/0001-the-sandbox-profile-allows-cargo-writes-and-excludes-gh.md).

## Licence

bushido is licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
