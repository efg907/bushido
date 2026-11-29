# ADR 0011 — The hooks and the installer are one Rust binary

- **Status:** Accepted; how the binary is installed is superseded by ADR 0019
- **Date:** 2026-11-28

## Context
`guard-bash` parses untrusted text with regular expressions, and the installer's settings merge is order-sensitive and must be idempotent. Bushido asks parsers for fixtures and a fuzz target and logic with invariants for property tests, and asks tests to be measured by mutation testing. Bash has no mature tool for any of the three.

## Decision
The hooks and the installer are subcommands of one `bushido` binary in a Cargo workspace (`crates/bushido`). It is built from a clone with `cargo install --path crates/bushido`, which needs a Rust toolchain and registry access and nothing else. Hooks are registered by absolute path to that binary. The toolchain is pinned in `rust-toolchain.toml`. The gate is `cargo fmt --check`, clippy with `-D warnings` and the pedantic group, nextest, doctests, and, outside `just check` because it takes about a minute, `just mutants`.

## Alternatives
- **bats-core with shfmt:** the idiomatic bash setup, and enough for glue. It cannot fuzz, property-test or mutate.
- **Python:** needs an interpreter and gives no stronger test tools than Rust.
- **Prebuilt binaries from CI:** unnecessary while every target machine can build.

## Consequences
The hooks, the installer and their tests are Rust, and the shipped files are embedded in the binary, so a clone and `cargo install` are the whole install. `guard-bash` parses commands with `brush-parser` (ADR 0013) and is fuzzed (`just fuzz`).
Revisit when: a target machine cannot build Rust.
