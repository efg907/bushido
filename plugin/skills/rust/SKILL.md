---
name: rust
description: How to write Rust that needs judgment: types, errors, ownership, concurrency, unsafe, modules, comments and dependencies. Use when writing, changing or reviewing Rust code.
---

What a machine checks is in the project's lints, `clippy.toml` and hooks, and their failures say what to do. This covers the rest. A project's own `CONTRIBUTING.md` or `AGENTS.md` wins where it differs. Testing techniques are in `/bushido:test`.

## Types
- **Make invalid states unrepresentable.** Two `bool`s that cannot both be true are an `enum`. An `Option` that is "always `Some` when X" belongs inside X's variant. A value with a rule (non-zero, in range, non-empty) is a newtype with a private field and one checked constructor: parse once at the boundary, and everything inside trusts the type. Two arguments of the same primitive type want newtypes, so they cannot be swapped.
- **Match your own enums exhaustively.** No `_` arm, so a new variant makes the compiler list every place that must decide what it means. Wildcards are for foreign `#[non_exhaustive]` enums and open sets such as integers.
- **Implement the standard traits** rather than inventing methods: `From`/`TryFrom`, `Display`, `FromStr`, `Default`, `Iterator`. Derive `Clone`, `PartialEq`, `Eq`, `Hash` and `Copy` only when they are true; `Copy` on a type that may grow a heap field is a future breaking change.
- **Static dispatch by default.** `Box<dyn Trait>` when the type is chosen at run time, or when a generic parameter would spread through every caller for nothing. Async trait methods are native (`fn f(&self) -> impl Future<Output = T> + Send`); no `async-trait`.
- `#[non_exhaustive]` on public types that will grow; `#[must_use]` where the result is the point.

## Errors
- Library crates define an error `enum` with `thiserror`, named for what failed (`DecodeError`), `#[non_exhaustive]`, keeping its cause with `#[source]` or `#[from]`. Binaries and tooling use `anyhow` with `.context("what we were doing")`.
- A variant exists for a failure a caller would handle differently. If no caller could tell two apart, they are one.
- A corrupt file, a missing device and a full disk are ordinary results, never panics. Panics are for broken invariants in your own code. `expect("…")` states why failure is impossible; if that sentence is not true, return an error.
- Messages are lowercase, unpunctuated, and do not repeat their source: `"failed to open output device"`.

## Ownership and concurrency
- Take the weakest thing that works (`&str`, `&[T]`, `&Path`); take ownership only to keep the value. A `.clone()` added to please the borrow checker is a question: who should own this?
- Return iterators rather than collecting a `Vec` the caller may not need.
- **Share by communicating.** State has one owner thread, reached through channels. A mutex is for small, rarely contended data, with a comment saying why.
- Blocking work (files, decoding, SQLite) never runs on async workers. Never hold a lock across `.await`.
- Threads are named and joined. Shutdown happens by dropping the handle or closing the channel, not by a method callers must remember.
- Atomics are `Relaxed` for independent flags and counters. If two atomics must agree, make them one value.

## `unsafe`
Wrap each FFI resource in a small safe type whose constructor establishes the invariant and whose `Drop` releases it, so `unsafe` never reaches a signature. Every `unsafe` block carries a `// SAFETY:` comment naming the invariant it relies on.

## Modules
- A crate's `lib.rs` re-exports its public surface, so users write `crate_name::Track`. No glob re-exports, no `prelude`.
- Third-party types stay out of public signatures unless they are the point (`std`, a channel's ends). Database, parser and FFI types are implementation details.

## Comments
| To say | Write it in |
| --- | --- |
| What an item is, how to call it, what it returns | `///` rustdoc: a summary sentence, then what the signature cannot say, with `# Errors` and `# Panics` |
| How a module fits together | `//!` at the top of the module |
| A rule the whole design keeps | The project's architecture document |
| Why a change was made, and what it ruled out | The pull request's description |
| Why a setting must stay as it is | A comment beside it |

## Dependencies
Add one only when code needs it, after asking whether it is maintained, whether something in the tree already does it, and whether `std` could. In a workspace its version goes in `[workspace.dependencies]`. Change the lockfile with `cargo update --precise <crate>@<version>`, so a pull request changes only what it says.
