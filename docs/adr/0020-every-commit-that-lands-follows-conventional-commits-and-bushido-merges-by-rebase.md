# ADR 0020 — Every commit that lands follows Conventional Commits, checked by `committed`, and bushido merges by rebase

- **Status:** Accepted
- **Date:** 2026-11-28

## Context
release-plz sets each version from the commit messages since the last release (ADR 0019): `feat:` and `fix:` raise the patch below 1.0.0, and a commit marked breaking raises the minor. A message in another form is counted as a patch, and an unmarked breaking change ships as one. Nothing checked any of this.

The specification governs what lands in history: tools read "the types of commits landed". It takes no position on how to merge. Its FAQ offers a squash merge as a way to spare outside contributors the format, the maintainer writing the message as the pull request lands, and it asks for a commit that fits two types to be split, and a wrong type to be fixed with `git rebase -i` before merging. A squash merge lands one commit per pull request, from its title; a rebase merge lands every commit on the branch; a merge commit lands the branch and GitHub's `Merge pull request #N`, which is not in the format. bushido asks for one logical change per commit, and every commit in this repository is written by its owner or by Claude under the hook. The projects bushido sets up have the same need and no starting configuration for prek at all, though their `justfile` runs it.

`committed` 1.1.12 (crate-ci, Rust, a prek `commit-msg` hook) checks the Conventional Commits form. Probed against this repository: its defaults reject every commit in the history, because they also require a capitalised subject of at most 50 columns, which the specification does not. With `subject_capitalized = false` and `subject_length = 72` it accepts the history and rejects a missing type, an unknown type, and a subject not in the imperative mood. It accepts `feat:add`, with no space after the colon, which the specification forbids.

## Decision
Every commit that lands on a project's main branch follows [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/): each commit under a rebase merge, the pull request title under a squash merge. This repository merges by rebase only, so each commit lands as written, and every `feat:` and `fix:` is its own changelog entry and can be bisected and reverted alone. Messages use the types `build`, `chore`, `ci`, `docs`, `feat`, `fix`, `perf`, `refactor`, `revert`, `style` and `test`, a lowercase imperative description, and a subject of at most 72 columns. A breaking change to the versioned interface (ADR 0019) is marked with `!` or a `BREAKING CHANGE:` footer.

- `committed.toml` holds these rules, and `.pre-commit-config.yaml` runs `committed` as a `commit-msg` hook, with `default_install_hook_types` so that `prek install` installs it. The hook runs only in a clone where `prek install` has run.
- `guard-bash` refuses `git commit -n`, git's short form of `--no-verify`, alone or in a cluster such as `-nm`, as it already refused `--no-verify` (ADR 0013), so a commit Claude makes cannot skip the hook.
- While you work, the `commit-msg` hook accepts `fixup!` and `squash!` commits (`git commit --fixup=<commit>`), so a fix to an earlier commit on the branch is recorded as one. Before merging, `git rebase --autosquash main` folds each into its target, and `git push --force-with-lease` updates your own branch; `guard-bash` refuses only `--force` and `-f`.
- A second entry for the same pinned hook, `committed-lands` (stage `manual`, `committed`'s defaults), checks what lands and refuses a `fixup!` or WIP commit. In this repository, `.github/workflows/commits.yml` runs it on each commit of a pull request and reports every message that fails, so nothing unfolded can merge. It is also the backstop for a clone without the hook. It does not check the title, which a rebase merge does not land.
- The project layer ships `committed.toml` and a starter `.pre-commit-config.yaml` as templates, so `bushido add` gives a project the local check, and `bushido update` adds them to a project that has neither. No workflow ships; a project that merges by squash checks its pull request titles in its own CI.
- `rules/bushido.md` asks for Conventional Commits in every project, a project's own instructions overriding it, and says how to choose the type and when to mark a change breaking, which no check can tell. The format is stated there because many projects have no check.

## Alternatives
- **commitlint:** needs Node in every project.
- **`conventional-pre-commit`:** a Python hook that takes the allowed types as hook arguments. It checks neither the subject's length nor its mood, and its rules live in each project's hook arguments rather than one file.
- **The `crate-ci/committed` GitHub action:** at v1.1.12 its `action/entrypoint.sh` downloads the release binary with `wget` and verifies no checksum, and its inputs take a commit range, not the title.
- **A check in `guard-bash`:** sees only the commits Claude makes, and only when the message is in the command line.
- **Let fixes to earlier commits land as commits of their own:** the history then records each mistake beside the change it broke, and neither can be reverted or bisected alone.
- **Squash merges for this repository:** one commit per pull request, so a branch's separate changes reach `main` as one, which cannot be bisected or reverted in parts, and the commit check on the branch guards nothing that lands.

## Consequences
A clone checks commits only after `prek install`; until then, CI is the only check. A project with its own `.pre-commit-config.yaml` keeps it, and `bushido status` shows the template as `untracked` until it takes the hook. The repository settings allow rebase merges only. A branch's history is what lands, so it is curated before merging: every commit one logical change, every fix folded into the commit it fixes. `feat:add` passes. The rules and the version of `committed` are kept in two places, this repository's and the template's, and `tests/test-settings.sh` fails when they differ.
Revisit when: `committed` checks the space after the colon, or release-plz reads breaking changes from something other than commit messages.
