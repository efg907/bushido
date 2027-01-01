---
name: init
description: "Set up the bushido contract in a project: a justfile whose `check` is the full gate and whose `fix` formats and autofixes, and a prek config. Follow it only from a layer's `init` skill, or when the owner asks to set a project up."
user-invocable: false
---

The bushido hooks run `just fix <file>` after each edit and `just check` before Claude stops. A gate that checks nothing still says "done", so the point here is a `check` that runs everything the project has.

1. Read what the project already uses: its manifests (`Cargo.toml`, `pyproject.toml`, `package.json`, …), CI workflows, an existing `justfile`, `Makefile` or `.pre-commit-config.yaml`. The project's own tools win over the presets below.
2. Draft a `justfile` that starts with `set positional-arguments`, so file paths reach the recipes quoted, and has three recipes:
   - `check`: the whole gate. The formatter in check mode, the linter with warnings as errors, the type checker if there is one, the tests, and `prek run --all-files`.
   - `fix +files`: the formatter and autofixers on the given files, ending with `prek run --files "$@" >/dev/null || prek run --files "$@"`. prek exits non-zero when a hook rewrites a file, so the second run is what reports what is still broken.
   - `test`: the tests, taking a filter or the runner's own arguments.
3. Draft a `.pre-commit-config.yaml` with prek's `repo: builtin` hooks (`trailing-whitespace`, `end-of-file-fixer`, `mixed-line-ending`, `check-merge-conflict`, `check-yaml`, `check-toml`, `check-json`), markdownlint (`https://github.com/igorshubovych/markdownlint-cli`, id `markdownlint-fix`, with `MD013: false` in `.markdownlint.yaml`, since Markdown is never hard-wrapped) and the language hooks below. Pin each remote `rev` to the newest tag (`git ls-remote --tags <repo>`), never a remembered one.
4. Never overwrite an existing file: show the proposed file or diff and ask. A project that has a gate under another name keeps it, and `check` calls it.
5. Run `just check`. Report the commands it ran and what failed. A failure in existing code is the owner's to schedule: report it, don't fix it unasked.
6. If a fresh worktree needs setup the main checkout already did (a build cache to copy, dependencies to install), add a `setup-worktree main` recipe: the layer's `build` skill runs it inside each new worktree, given the main checkout's path.
7. If `just` or `prek` is missing, say so and name the install (`brew install just prek`, or `cargo install just prek --locked`).
8. If the project has more than a few modules and no `ARCHITECTURE.md`, draft one: the module map in a few lines, then each invariant the whole design keeps, naming the test or type that enforces it. A diagram goes in only with the check that compares it to the code and fails on a difference. Show it and ask.

`CLAUDE.md` and `AGENTS.md` are `/init`'s job, not this skill's.

## Presets

Probed on 2026-12-19: `cargo fmt -- <file>` with cargo 1.100 and rustfmt 1.11 formatted every file of the crate, and ruff-pre-commit v0.17.8 under prek 0.5.12 fixed a file on the first run, exited 1, and exited 0 on the second.

**Rust.** `cargo fmt` formats the whole workspace even when given a file, so `fix` runs it plainly.

```just
set positional-arguments

check:
    cargo fmt --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked
    prek run --all-files

fix +files:
    cargo fmt
    prek run --files "$@" >/dev/null || prek run --files "$@"

test *args:
    cargo test --workspace --locked "$@"
```

Use `cargo nextest run` in place of `cargo test` when the project has nextest, plus `cargo test --doc`, which nextest skips.

**Python (uv).** ruff runs as prek hooks (`https://github.com/astral-sh/ruff-pre-commit`, ids `ruff-check` with `args: [--fix]` and `ruff-format`), so `fix` is prek alone and `check` adds the tests. Add the project's type checker to `check` if it has one. `just test -k <expr>` filters.

```just
set positional-arguments

check:
    prek run --all-files
    uv run pytest

fix +files:
    prek run --files "$@" >/dev/null || prek run --files "$@"

test *args:
    uv run pytest "$@"
```

**Other languages:** find the ecosystem's formatter, linter and test runner in their current documentation, run each once on this project, and only then write the recipe.
