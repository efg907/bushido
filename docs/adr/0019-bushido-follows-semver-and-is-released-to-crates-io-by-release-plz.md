# ADR 0019 — bushido follows Semantic Versioning and is released to crates.io by release-plz

- **Status:** Accepted
- **Supersedes:** ADR 0011, for how the binary is installed
- **Date:** 2026-11-28

## Context
`bushido update` upgrades through Cargo (ADR 0018), which needs a registry and versions it can order. bushido was installed from a clone with `cargo install --path crates/bushido`, had never been released, and recorded no version anywhere. Its files are now kept in shared places, the project record committed with each repository, so one machine's bushido can meet a record written by another's. Commit messages in this repository already follow Conventional Commits.

## Decision
bushido is published to crates.io as `bushido` and installed with `cargo install bushido --locked`. Its version follows Semantic Versioning as Cargo applies it: below 1.0.0 a breaking change raises the minor number and anything else the patch. The versioned interface is:

- the commands, their arguments and their exit status;
- the files bushido keeps, `~/.claude/bushido.json` and `.claude/bushido-adopted.json`;
- what each hook blocks or asks about.

Raising a file's `format` (ADR 0014, ADR 0016) or removing or renaming a command or flag is breaking. A template or rule changing is not, because `update` replaces a file you have not edited and reports one you have (ADR 0017). The library target serves the tests and the fuzz target and is not part of the interface.

Both files record the version that last changed them, and a binary older than that refuses to write either, so it cannot put back the templates a newer one replaced. A release carries no pre-release part; the build fails otherwise.

release-plz 0.4.3, pinned in `.github/workflows/release.yml` and run on each push to `main`, opens a pull request that sets the next version from the commits since the last release and updates the changelog. Merging it publishes the crate by crates.io trusted publishing (supported since release-plz 0.3.146), tags `v<version>`, and creates the GitHub release. The workflow runs `just check` in a read-only job first and publishes only if it passes, because a release pull request opened with the default `GITHUB_TOKEN` gets no CI run of its own. `just check` includes `cargo package`, which builds the crate from its packaged files. release-plz's API check (`semver_check`) is off, because the API is not the interface.

## Alternatives
- **Install from git tags (`cargo install --git … --tag`):** `update` would have to find the newest tag itself, and Cargo could not order versions for it.
- **cargo-release or release by hand:** either leaves the version bump and changelog to memory.
- **A crates.io API token in a repository secret:** a long-lived credential where trusted publishing needs none.

## Consequences
The first publish of a new crate cannot use trusted publishing, so 0.1.0 is published by hand with `cargo publish -p bushido`, after which the crate's trusted publisher is configured on crates.io. The release workflow repeats `ci.yml`'s setup steps, because calling `ci.yml` as a reusable workflow needs the `$/` form zizmor asks for and actionlint 1.7.12 rejects; fold them back into a call once actionlint accepts it. A commit marked breaking (`feat!:` or a `BREAKING CHANGE:` footer) is what raises the minor number, so a breaking change must be marked.
Revisit when: bushido reaches 1.0.0.
