# bushido

Engineering principles, guard hooks and a task contract for Claude Code, shipped as one Rust binary that installs a user layer in `~/.claude` and a project layer in each repository; this repository is its own first `bushido add`.

## Commands
- `just check` — the full gate: prek (whitespace, shellcheck, actionlint, zizmor), the tests, `cargo fmt --check`, clippy, and `cargo package`. Done means it passes.
- `just fix <files>` — format and autofix the given files.
- `just test <filter>` — run the tests that match the filter.
- `just mutants` — mutation testing; run it on the diff (`cargo mutants -p bushido --in-diff <(git diff main)`) before a change is done.
- `just fuzz` and `just probe` — the fuzz target for `guard-bash`, and a live `claude -p` against the hooks.

## Layout
- `crates/bushido/src/hook/` — the five hooks: parse the hook input, decide, answer. `shell.rs` parses bash for `guard-bash`.
- `crates/bushido/src/install/` — `add`, `update`, `remove` and `status`: the settings merge, the template drift record, `~/.claude/bushido.json`.
- `crates/bushido/src/upgrade.rs`, `version.rs` — the `cargo install` step of `update`, and the version every record carries.
- `crates/bushido/user/.claude/`, `crates/bushido/project/` — the layers, embedded in the binary. Changing one changes every machine and project on its next `update`.
- `crates/bushido/tests/` — the behavior specification. Treat it as the oracle.
- `tests/` — the settings invariants and the live probe. `fuzz/` — the `guard-bash` fuzz target.
- `docs/adr/` — architecture decisions. Read the ones that govern a change before making it.

## Invariants
- Every file under `crates/bushido/project/` but `.gitignore` is a `Template` — enforced by `every_shipped_project_file_but_the_gitignore_is_a_template`.
- The published crate builds from its own files — enforced by `cargo package` in `just check`.
- A guard that cannot parse its input refuses (ADR 0012) — enforced by `every_guard_fails_closed_on_input_it_cannot_parse`.
- Merging settings twice is merging once, and the user's own keys and hooks survive — enforced by property tests in `install/settings.rs`.
- No test touches the machine running it: every test uses a temporary home, and a command line test also gets its own `PATH` and a Cargo that refuses — enforced by review and by `cli()` in `tests/install.rs`.
- This repository is a clean bushido project: no template is `behind`, `diverged`, `untracked` or `missing` — enforced by `tests/test-settings.sh`.

## Conventions
- Every commit follows Conventional Commits, and pull requests merge by rebase, so each commit lands as written (ADR 0020); the commits set the next version (ADR 0019).
- Fix an earlier commit on your branch with `git commit --fixup=<commit>`; before merging, `git rebase --autosquash main` and `git push --force-with-lease`. CI refuses a `fixup!` commit, so none lands.
- Errors name what failed and how to fix it. Comments are rare and cite an ADR.
- Write each Markdown paragraph or list item on one line.

## Gotchas
- `prek run --all-files` skips untracked files, so `just check` passes without linting a new file: `git add -N` it first.
- prek treats any nested `.pre-commit-config.yaml` as a project of its own; `.prekignore` keeps it from running the shipped template as one.
- The `committed` version is pinned twice, in `.pre-commit-config.yaml` and the template's; `tests/test-settings.sh` fails until both match.
- A hook runs from `~/.cargo/bin/bushido`, not from the tree you are editing: `cargo install --path crates/bushido --locked` before trying a hook change in a live session.
