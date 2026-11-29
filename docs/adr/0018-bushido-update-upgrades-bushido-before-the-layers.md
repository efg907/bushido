# ADR 0018 — `bushido update` upgrades bushido before it updates the layers

- **Status:** Accepted
- **Date:** 2026-11-28

## Context
The layers bushido writes are embedded in the binary, so a binary can only bring the layers up to its own version. Upgrading bushido and updating the layers were two steps that are always taken together, and taking only the first leaves the hooks of a new binary running against the user layer of an old one. Cargo runs nothing after `cargo install`, and `cargo install` of a version already installed does nothing.

## Decision
When the user layer is in its scope, `bushido update` first runs `cargo install bushido --locked` with the Cargo in `$CARGO`, or `cargo`. It then asks the binary at its own path, which is the path the hooks run, for its version. If Cargo replaced it with a newer version, the old process runs the new binary as `bushido update --no-upgrade` with the same scope and flags, and exits with its status, because only the new binary carries the new layers. If Cargo installed an older version, the update stops before anything runs it, naming how to reinstall. Otherwise the binary updates the layers itself. The upgrade runs only when the binary is in Cargo's install directory (`$CARGO_INSTALL_ROOT/bin`, else `$CARGO_HOME/bin`, else `~/.cargo/bin`); a development build in `target/`, or a bushido installed some other way, skips it with a note, because `cargo install` would put a second bushido beside it while the hooks kept running this one. `--no-upgrade` skips it on request, `--dry-run` reports the command without running it and then what this binary would write, and `update --project` never upgrades. A Cargo that cannot run or fails stops the update and names `--no-upgrade`.

## Alternatives
- **Let the hooks update the layers when the binary is newer:** a hook would rewrite `~/.claude` and every project in the middle of a session, unseen, under a hook timeout.
- **Download and replace the binary itself, as `rustup self update` does:** duplicates what Cargo already does, and needs prebuilt binaries for every platform.
- **Update the layers with the running binary after `cargo install`:** it would write the old version's layers.

## Consequences
`bushido update` needs network access and a Rust toolchain unless `--no-upgrade` is passed. A binary installed from a clone with `cargo install --path` sits in Cargo's install directory, so the first `update` asks Cargo for the crates.io one; whether Cargo replaces it without `--force` is unverified (below), and if it refuses, the error names `--no-upgrade`.
Revisit when: bushido ships prebuilt binaries, so that installing it no longer needs a Rust toolchain.

## Currently unverifiable
Whether `cargo install bushido --locked` replaces a binary installed with `cargo install --path` without `--force`. It needs `bushido` on crates.io; the first `bushido update` after the first publish settles it.
