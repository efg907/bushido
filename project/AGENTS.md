# <Project>

<One sentence: what this is and who depends on it.>

## Commands
- `just check` — the full gate: format check, lint, type check, tests. Must pass before any change is done.
- `just fix <files>` — format and autofix the given files.
- `just test <filter>` — run a subset of tests.

## Layout
- `src/<core>/` — pure domain logic. No I/O.
- `src/<adapters>/` — I/O at the edges: network, disk, database.
- `tests/` — behavior specifications. Treat as the oracle.
- `docs/adr/` — architecture decisions. Read before changing anything they govern.

## Invariants
<Facts that must always hold. Each names its enforcement: a type, a test, or a check.>
- <e.g. Every external input is parsed into a `Validated*` type in `src/adapters/` — enforced by type.>

## Conventions
<Only what differs from the ecosystem's defaults. If it's idiomatic, leave it out.>

## Gotchas
<Non-obvious traps that have caused defects before. Delete each one once a check enforces it.>
