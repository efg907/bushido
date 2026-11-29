# <Project>

<One sentence: what this is and who depends on it.>

## Commands
- `just check` — the full gate: format, lint, types, tests. Done means it passes.
- `just fix <files>` — format and autofix the given files.
- `just test <filter>` — run the tests that match the filter.

## Layout
- `src/<core>/` — pure domain logic. No I/O.
- `src/<adapters>/` — I/O at the edges: network, disk, database.
- `tests/` — the behavior specification. Treat it as the oracle.
- `docs/adr/` — architecture decisions. Read the ones that govern a change before making it.

## Invariants
<Facts that must always hold. Each names its enforcement: a type, a test, or a check.>
- <e.g. Every external input is parsed into a `Validated*` type in `src/adapters/` — enforced by type.>

## Conventions
<Only what departs from the ecosystem's defaults.>

## Gotchas
<Non-obvious traps that have caused defects. Delete each once a check enforces it.>
