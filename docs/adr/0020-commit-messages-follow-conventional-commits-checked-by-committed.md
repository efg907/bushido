# ADR 0020 — Commit messages follow Conventional Commits, checked by `committed`

- **Status:** Accepted
- **Date:** 2026-11-28

## Context
release-plz sets each version from the commit messages since the last release (ADR 0019): `feat:` and `fix:` raise the patch below 1.0.0, and a commit marked breaking raises the minor. A message in another form is counted as a patch, and an unmarked breaking change ships as one. This repository allows merge, squash and rebase merges, and a squash merge of several commits takes the pull request title as its message. Nothing checked any of this. The projects bushido sets up have the same need and no starting configuration for prek at all, though their `justfile` runs it.

`committed` 1.1.12 (crate-ci, Rust, a prek `commit-msg` hook) checks the Conventional Commits form. Probed against this repository: its defaults reject every commit in the history, because they also require a capitalised subject of at most 50 columns, which the specification does not. With `subject_capitalized = false` and `subject_length = 72` it accepts the history and rejects a missing type, an unknown type, and a subject not in the imperative mood. It accepts `feat:add`, with no space after the colon, which the specification forbids.

## Decision
Commit messages and pull request titles follow [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/), with the types `build`, `chore`, `ci`, `docs`, `feat`, `fix`, `perf`, `refactor`, `revert`, `style` and `test`, a lowercase imperative description, and a subject of at most 72 columns. A breaking change to the versioned interface (ADR 0019) is marked with `!` or a `BREAKING CHANGE:` footer.

- `committed.toml` holds these rules, and `.pre-commit-config.yaml` runs `committed` as a `commit-msg` hook, with `default_install_hook_types` so that `prek install` installs it. The hook runs only in a clone where `prek install` has run.
- `guard-bash` refuses `git commit -n`, git's short form of `--no-verify`, alone or in a cluster such as `-nm`, as it already refused `--no-verify` (ADR 0013), so a commit Claude makes cannot skip the hook.
- In this repository, `.github/workflows/commits.yml` runs the same hook on a pull request's title, with the ` (#N)` a squash merge appends, and on each of its commits except merge commits, runs again when the title is edited, and reports every message that fails. It is the backstop for a clone without the hook.
- The project layer ships `committed.toml` and a starter `.pre-commit-config.yaml` as templates, so `bushido add` gives a project the local check, and `bushido update` adds them to a project that has neither. No workflow ships; a project checks pull request titles in its own CI.
- `rules/bushido.md` asks for Conventional Commits in every project, a project's own instructions overriding it, and says how to choose the type and when to mark a change breaking, which no check can tell. The format is stated there because many projects have no check.

## Alternatives
- **commitlint:** needs Node in every project.
- **`conventional-pre-commit`:** a Python hook that takes the allowed types as hook arguments. It checks neither the subject's length nor its mood, and its rules live in each project's hook arguments rather than one file.
- **The `crate-ci/committed` GitHub action:** at v1.1.12 its `action/entrypoint.sh` downloads the release binary with `wget` and verifies no checksum, and its inputs take a commit range, not the title.
- **A check in `guard-bash`:** sees only the commits Claude makes, and only when the message is in the command line.

## Consequences
A clone checks commits only after `prek install`; until then, CI is the only check. A project with its own `.pre-commit-config.yaml` keeps it, and `bushido status` shows the template as `untracked` until it takes the hook. Merge commits are not checked, and GitHub's `Merge pull request #N` commit is not in the format; allowing only squash and rebase merges in the repository settings removes them. A commit's subject is checked as written, and a squash merge of a single commit appends ` (#N)` to it unchecked. `feat:add` passes. The rules and the version of `committed` are kept in two places, this repository's and the template's, and `tests/test-settings.sh` fails when they differ.
Revisit when: `committed` checks the space after the colon, or release-plz reads breaking changes from something other than commit messages.
