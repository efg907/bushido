---
name: init
description: "Set up the bushido contract in a project: a justfile whose `check` is the full gate and whose `fix` formats and autofixes, a prek config, and on GitHub a protected main branch that takes only squash-merged pull requests with Conventional Commit titles. Use when a project has no justfile, or its `check` does not run the formatter, linter and tests."
disable-model-invocation: true
---

The bushido hooks run `just fix <file>` after each edit and `just check` before Claude stops. A gate that checks nothing still says "done", so the point here is a `check` that runs everything the project has.

1. Read what the project already uses: its manifests (`Cargo.toml`, `pyproject.toml`, `package.json`, …), CI workflows, an existing `justfile`, `Makefile` or `.pre-commit-config.yaml`. The project's own tools win over the presets below.
2. Draft a `justfile` that starts with `set positional-arguments`, so file paths reach the recipes quoted, and has three recipes:
   - `check`: the whole gate. The formatter in check mode, the linter with warnings as errors, the type checker if there is one, the tests, and `prek run --all-files`.
   - `fix +files`: the formatter and autofixers on the given files, ending with `prek run --files "$@" >/dev/null || prek run --files "$@"`. prek exits non-zero when a hook rewrites a file, so the second run is what reports what is still broken.
   - `test`: the tests, taking a filter or the runner's own arguments.
3. Draft a `.pre-commit-config.yaml` with prek's `repo: builtin` hooks (`trailing-whitespace`, `end-of-file-fixer`, `mixed-line-ending`, `check-merge-conflict`, `check-yaml`, `check-toml`, `check-json`) and the language hooks below. Pin each remote `rev` to the newest tag (`git ls-remote --tags <repo>`), never a remembered one.
4. Never overwrite an existing file: show the proposed file or diff and ask. A project that has a gate under another name keeps it, and `check` calls it.
5. Run `just check`. Report the commands it ran and what failed. A failure in existing code is the owner's to schedule: report it, don't fix it unasked.
6. If a fresh worktree needs setup the main checkout already did (a build cache to copy, dependencies to install), add a `setup-worktree main` recipe: the worktree hook runs it inside each new worktree, given the main checkout's path.
7. If `just` or `prek` is missing, say so and name the install (`brew install just prek`, or `cargo install just prek --locked`).
8. If the project has more than a few modules and no `ARCHITECTURE.md`, draft one: the module map in a few lines, then each invariant the whole design keeps, naming the test or type that enforces it. A diagram goes in only with the check that compares it to the code and fails on a difference. Show it and ask.
9. If the repository is on GitHub (`gh repo view`), set up how changes land: squash-merged pull requests with Conventional Commit titles, onto a protected main branch with linear, signed history. Show the owner what changes and do it on their yes, since it changes the repository's settings for everyone.
   - Copy `${CLAUDE_SKILL_DIR}/github/pr-title.yml` to `.github/workflows/` and `${CLAUDE_SKILL_DIR}/github/committed.toml` to the root. Add the committed hook below to the prek config. It checks only the pull request title, in CI: branch commits are folded away by the squash.
   - Land that on a branch through a pull request, so CI and the title check have run once: a required check that has never run blocks every merge.
   - Then run `${CLAUDE_SKILL_DIR}/github/protect.sh <owner>/<repo> <each CI check, as its run names it> title`. Read the names from `gh pr checks`. It turns on the GitHub ruleset in `ruleset.json` (no direct pushes or force pushes, a pull request with passing checks, linear history, signed commits, squash only) and sets the squash commit to the pull request's title and body.
   - GitHub signs the squash commit, but its signed-commits rule also checks the branch's own commits: an unsigned one blocks the merge. Before turning the ruleset on, check that `git log --show-signature -1` shows a good signature and that GitHub reports the last pushed commit as verified (`gh api repos/<owner>/<repo>/commits/<sha> --jq .commit.verification.verified`). If not, the owner sets up signing: a key registered on their GitHub account as a signing key, then `git config --global gpg.format ssh`, `user.signingkey` and `commit.gpgsign true`. That is theirs to do.

```yaml
  - repo: https://github.com/crate-ci/committed
    rev: 02af07ed1d11ad69a96ab75f08c9831a4e2c00da # frozen: v1.1.12
    hooks:
      - id: committed
        alias: committed-title
        name: committed (pull request title)
        args: [--commit-file]
        stages: [manual]
```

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
