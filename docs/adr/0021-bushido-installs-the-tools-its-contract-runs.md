# ADR 0021 — bushido installs `just` and `prek`, and a project with a justfile needs `just`

- **Status:** Accepted
- **Date:** 2026-11-29

## Context
The project contract runs on two tools: the hooks call `just`, and the `justfile` template calls `prek`. Both are Rust programs published on crates.io under those names (`just` 1.59.0 and `prek` 0.5.12 as of this date). bushido said only "needs `just`", and a machine without it was treated like a project without a contract: `post-edit` and `stop-gate` did nothing, so the gate switched off with no message. A machine without `prek` failed loudly, but only inside `just check`. bushido relies on prek features that may be recent: `repo: builtin`, `.prekignore` and `--commit-msg-filename`. Cargo has no binary dependencies, so `cargo install bushido` cannot bring either tool.

## Decision
- A hook in a project with a justfile (`justfile` or `.justfile`, in any case) on a machine without `just` refuses, naming `bushido update` and `cargo install just --locked`. A project without a justfile still has no contract, and its hooks do nothing.
- `bushido add` and `bushido update` find each tool on `PATH` and ask it for its version, then act on the rule `update` uses for bushido itself (ADR 0018):
  - **Missing:** `cargo install` it.
  - **In Cargo's install directory:** `update`, when the user layer is in its scope, reinstalls it in the same `cargo install` as bushido, which keeps it current; `add` reinstalls it only when it is older than the minimum.
  - **Installed some other way, such as by Homebrew:** never touched. A version older than the minimum, or one bushido cannot read, is reported, with the advice to upgrade it the way it was installed.
- The minimum is the oldest version bushido was tested with: `just` 1.45.0 and `prek` 0.5.12. A tool in Cargo's install directory that `PATH` does not reach is reported, with the directory to add. Each tool is reported once, after any install, as it then stands; when `update` hands the layers to a newer bushido, the newer one reports.
- `--dry-run` names the `cargo install` it would run. `update --no-upgrade`, `update --project` and `bushido status` install nothing and report each missing or too-old tool.

## Alternatives
- **Depend on `just` and `prek` as libraries:** neither offers a library API meant for other programs, and bushido would carry both and release with them.
- **Install the tools with mise, aqua or cargo-binstall:** each adds the prerequisite it would remove.
- **Install the tools whenever they are not Cargo's:** a second copy beside Homebrew's shadows it, or is shadowed, by `PATH` order.

## Consequences
`cargo install bushido --locked` and `bushido add` are the whole setup on a machine with a Rust toolchain. A first `add` on a bare machine compiles `just` and `prek` from source, which takes minutes. A minimum rises only when bushido starts to rely on something newer, and the tests then pin the new version. bushido checks the tools on its own `PATH`; the hooks run with Claude Code's environment, whose `PATH` can differ (an app launched from the Dock may not see `~/.cargo/bin`), and the hook's error is the check that holds there. A pre-release `just` or `prek` counts as the release it leads to. ADR 0004 and ADR 0005 no longer read a missing `just` as a missing recipe.
Revisit when: Cargo supports binary dependencies, or bushido ships prebuilt binaries.
