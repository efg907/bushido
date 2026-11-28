# Testing in Rust

These are the commands one real Rust workspace runs for each technique. Check a tool's current
version and flags with `cargo add`, `cargo <tool> --help`, or its documentation before relying
on them.

| Technique | Tool | Notes |
| --- | --- | --- |
| Test runner | `cargo nextest run --workspace --all-features --locked` | nextest does not run doctests: also run `cargo test --doc --workspace --all-features --locked`. |
| Property tests | `proptest` | Commit `proptest-regressions/` for failures that exposed a defect. Delete a regression that only exposed a bad test. |
| Fixtures | Small files committed beside the tests | Put the regenerating command in a `README.md` next to them. |
| Fuzzing | `cargo-fuzz` (libFuzzer), in a `fuzz/` workspace of its own | Needs a nightly toolchain: pin a dated nightly in `fuzz/rust-toolchain.toml`. Expose the entry point under `cfg(fuzzing)` so it is not public API. Run `cargo fuzz run --target <host> <target> <corpus> <seed-dir> -- -max_total_time=<s> -timeout=10`. |
| Mutation testing | `cargo-mutants` | On a diff: `git diff HEAD > target/mutants.diff && cargo mutants --in-diff target/mutants.diff -p <crate>`. Untracked files must be `git add -N` first or they are not in the diff. |
| Coverage | `cargo-llvm-cov` | `cargo llvm-cov nextest --workspace --all-features --locked --no-report`, then `cargo llvm-cov report --fail-under-lines <floor>`, and again with `--package <crate> --fail-under-lines 100` for pure-logic crates. Run `cargo llvm-cov clean --workspace` first when the numbers look stale. |
| Undefined behavior | Miri: `cargo +nightly miri test` | Set `MIRIFLAGS=-Zmiri-disable-isolation`, `PROPTEST_CASES` to a small number, and `PROPTEST_DISABLE_FAILURE_PERSISTENCE=true`. Exclude crates that call C (SQLite, for one): Miri cannot run foreign functions. Never assert bit-equality of two `powf` or `log10` results: Miri perturbs them. |
| Interleavings | `loom` | Build with `RUSTFLAGS="--cfg loom"`, a separate `CARGO_TARGET_DIR`, `--release`, and select the model tests by name. `--cfg loom` rebuilds every dependency. |
| Allocation guard | `nice-assert-no-alloc` | Wrap the real-time body in the guard in a test. A guard only catches the paths a test reaches. |
| Benchmarks | `divan` (CodSpeed compatible) | Run in CI where a number is compared; run by hand where it depends on the disk. |

Clippy and the lints catch what a machine can check; none of these replace judgment about
which invariant to state.
