# ADR 0001 — The sandbox profile allows `~/.cargo` writes and runs `gh` outside the sandbox

- **Status:** Accepted
- **Date:** 2026-11-28

## Context
`install.sh --with-sandbox` turns on Claude Code's Bash sandbox (Seatbelt on macOS). Probed with `tests/probe.sh` on macOS, with only `sandbox.enabled` and the allowed domains:

- `cargo build` failed writing the registry cache under `~/.cargo` (`Operation not permitted`).
- `gh api` failed TLS verification (`x509: OSStatus -26276`).
- `git ls-remote` over HTTPS and over SSH worked, although the documentation says SSH can fail.

## Decision
`settings.sandbox.json` sets `sandbox.filesystem.allowWrite` to `["~/.cargo"]` and `sandbox.excludedCommands` to `["gh *"]`. `tests/test-settings.sh` pins both; `tests/probe.sh` checks that all three commands succeed under them.

## Alternatives
- **Exclude `git push *`, `git fetch *`, `git pull *`:** the documented remedy for SSH, but excluded commands reach any host. Probed unnecessary.
- **Leave it to the user:** every cargo user would hit the first failure.

## Consequences
`gh` runs with full filesystem and network access. A Rust-only toolchain is assumed; other toolchains add their own paths.

Revisit when: Claude Code fixes `gh` under Seatbelt, or a second toolchain is supported.

## Currently unverifiable
The sandbox on Linux (bubblewrap): CI has no authenticated `claude`, and no Linux machine was available. A `git push` over SSH under the sandbox: only `ls-remote` was run. Run `just probe` on Linux to settle the first.
