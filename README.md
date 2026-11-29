# Bushido

Engineering principles, guard hooks, and a task contract for Claude Code, in two layers.

- **User layer** (`~/.claude`, every project): the principles (`rules/bushido.md`), a read-only `reviewer` agent, two skills (`adr` for decisions, `test` for verification), and five hooks.
- **Project layer** (one repo): `justfile` with `check`, `fix` and `test`, a starter prek configuration with a Conventional Commits check, a project settings file, a tests rule, and templates for `AGENTS.md`, `CLAUDE.md` and `.claude/invariants.md`.

## Layout

```text
crates/bushido/         the binary: the five hooks, the installer and the template drift report (ADR 0011)
  user/.claude/           the user layer it puts in ~/.claude
    rules/bushido.md        the principles, loaded in every session
    skills/adr/             record a decision
    skills/test/            choose and apply verification techniques; references/ per language
    agents/reviewer.md      read-only review of a diff
    settings.json           permission rules, merged into yours
    settings.sandbox.json   the opt-in sandbox profile
  project/                the project layer `bushido add <dir>` puts in a project: justfile, settings, tests rule, templates
tests/                  live probes and settings invariants; the Rust tests sit beside the code
docs/adr/               the decisions the code cites
```

The layers live inside the crate because they are embedded in the binary, and `cargo publish` packages only the crate's own directory.

The repo is its own first `bushido add`: it holds the project layer it ships, `bushido status .` shows every template current or edited, and `tests/test-settings.sh` fails if one drifts or if its commit rules differ from the ones it ships. It gates itself with the contract it ships: `just check` runs `prek` (whitespace, `shellcheck`, `actionlint`, `zizmor`), the tests, `cargo fmt --check` and clippy. CI runs it on Linux and macOS.

## Install

Needs a Rust toolchain. bushido installs the two tools the contract runs, `just` and `prek`, with `cargo install` when they are missing (ADR 0021).

```sh
cargo install bushido --locked
bushido add ~/code/project       # each project (defaults to .); sets up the user layer and the tools the first time
```

Then, from any directory:

```sh
bushido update                   # upgrade bushido, then update the user layer and every added project
bushido update --user            # upgrade bushido, then update the user layer only
bushido update --project api     # update one project, by path or the last part of its path; no upgrade
bushido update --with-sandbox    # also turn on the Bash sandbox (opt-in, ADR 0001)
bushido update --no-upgrade      # update the layers with the bushido you have
bushido remove api               # take a project off the list; its files stay
```

`update` runs `cargo install bushido --locked` first, and if that installed a newer bushido, the newer one writes the layers, since the layers are built into the binary (ADR 0018). It skips the upgrade, with a note, for a bushido outside Cargo's install directory, such as a development build. The same `cargo install` installs `just` or `prek` when either is missing and keeps them current when Cargo installed them; a copy from Homebrew or elsewhere is left alone, and reported if it is older than the version bushido is tested with (`just` 1.45.0, `prek` 0.5.12). A hook in a project with a justfile refuses, with the fix, on a machine without `just`. `add` and `update` take `--dry-run`, which writes nothing and shows what this bushido would change; `update --dry-run` also names the `cargo install` it would run first, and a newer release may change more. `~/.claude/bushido.json` lists the projects `update` walks and the version that last updated the user layer (ADR 0016). If one project fails, the others still update and the command fails at the end, naming it. `bushido status` says when the user layer is behind this bushido. An older bushido refuses to update layers a newer one wrote.

The shipped files are embedded in the binary. Hooks are registered by absolute path to the binary that last updated the user layer, so run `bushido update` after moving it. A re-run that changes nothing writes nothing. A file that would change is backed up under `~/.claude/backups/bushido-<unix time>/` first, a project's under `projects/<its absolute path>/`. `add` never overwrites a project file; `update` replaces only a file you have not edited since bushido wrote it (ADR 0017). Your own keys win in `settings.json`; the hook entries bushido owns are replaced by this version's, and yours are kept (ADR 0007). Hook scripts an earlier version put in `~/.claude/hooks/` are backed up and deleted (ADR 0015).

## Template drift

A project records each template as it adopted it in `.claude/bushido-adopted.json`; commit it. To see where each template stands (ADR 0014):

```sh
bushido status ~/code/project            # each template: current, edited, behind, diverged, untracked or missing
bushido diff ~/code/project              # what each template changed since you adopted it
bushido diff ~/code/project justfile | git -C ~/code/project apply   # take a `behind` change
bushido adopt ~/code/project justfile    # after reconciling a file by hand
```

`behind` means the template changed and your file is still the one you adopted; `bushido update` replaces it. `diverged` means both changed; `update` warns, and you reconcile the file and adopt it. A project set up before the record existed shows its customised files as `untracked` until you adopt them.

## The hooks

| Hook | Event | Does |
| --- | --- | --- |
| `guard-bash` | PreToolUse(Bash) | Blocks `--no-verify` and `git commit -n`, force-push, `reset --hard`, `rm -rf` of `/` or `~`. Parses the command and checks each simple command, including those in `$(…)`, `sh -c` and `eval`. A second layer, not the boundary: a value only the shell resolves, such as `rm -rf $DIR`, passes. |
| `guard-oracle` | PreToolUse(Edit\|Write) | Asks before an existing test, `justfile`, CI file, gate config (`.pre-commit-config.yaml`, `deny.toml`, `clippy.toml`, `rustfmt.toml`) or `.claude/settings.json` changes. Documentation never asks. A project adds patterns in `.claude/oracle-paths`. |
| `post-edit` | PostToolUse(Edit\|Write) | Runs `just fix <file>` if the project has it. |
| `stop-gate` | Stop | When the working tree has changes, runs `just check` and keeps Claude working if it fails. |
| `reinject` | SessionStart(compact) | Restores the precedence line and `.claude/invariants.md` after compaction. |

Each runs as `bushido hook <name>`, with an explicit `timeout` (ADR 0009). A hook does nothing in a project without the `justfile` contract.

## The project contract

`just check` is the whole gate. The template runs every prek stage; add a line for any gate prek does not run. `just fix <files>` formats and autofixes. Fill in `AGENTS.md` and `.claude/invariants.md`: the installer warns while they still hold template placeholders.

## Commit messages

Every commit that lands follows [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/), because release-plz sets each version from them (ADR 0020): each commit under a rebase merge, the pull request title under a squash merge. This repository merges by rebase only, so every commit on a branch lands as written. `committed.toml` holds the rules: the types `build`, `chore`, `ci`, `docs`, `feat`, `fix`, `perf`, `refactor`, `revert`, `style` and `test`, a lowercase imperative description, and a subject of at most 72 columns. Run `prek install` once per clone to check each commit as you make it, and `guard-bash` keeps Claude from skipping the check with `--no-verify` or `git commit -n`. In this repository, CI checks each commit of a pull request with the stricter `committed-lands` hook, which refuses a `fixup!` commit: fix an earlier commit with `git commit --fixup`, then `git rebase --autosquash main` before merging. A project gets `committed.toml` and a starter `.pre-commit-config.yaml` from `bushido add`, which check commits locally; one with its own `.pre-commit-config.yaml` keeps it and can take the hook from `bushido diff`. A project that merges by squash checks its pull request titles in its own CI.

## Versions and releases

bushido follows [Semantic Versioning](https://semver.org) as Cargo applies it: below 1.0.0 a breaking change raises the minor number and anything else the patch (ADR 0019). The versioned interface is the commands and their flags, the two files bushido keeps, and what each hook blocks or asks about. A template or rule changing is not breaking, because `update` takes it for every file you have not edited. Mark a breaking commit `feat!:` or with a `BREAKING CHANGE:` footer; the commit check cannot tell for you.

On each push to `main`, release-plz opens a pull request with the next version and the changelog. Merging it publishes to crates.io, tags `v<version>` and creates the GitHub release.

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
