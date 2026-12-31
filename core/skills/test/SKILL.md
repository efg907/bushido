---
name: test
description: "Choose and apply verification techniques: unit, property, fixture, fuzz and mutation testing, coverage, model checking, benchmarks. Use when writing, reviewing, or planning tests, fixing a bug, or changing logic with invariants, input parsing, concurrent or unsafe code, or hot paths."
user-invocable: false
---

An example test shows that code does the right thing once. Adversarial testing asks whether anything can make it do the wrong thing: generated inputs, hostile bytes, thread interleavings, deliberate mutations. Both are needed; the second is what makes the first trustworthy.

A project's own standards (`TESTING.md`, `AGENTS.md`, `.claude/rules/`) win; this skill fills the gaps.

## 1. Classify the code, then pick the technique

| Code | Technique | Why |
| --- | --- | --- |
| Logic with invariants (collections, state machines, arithmetic, newtypes) | Unit tests **and** property tests | Hand-picked examples miss the sequence of operations that breaks an invariant. State the invariant, generate the sequences, and let the machine look for the counterexample. |
| Anything with an inverse (parse and print, encode and decode, serialize and deserialize) | Round-trip property test | The inverse is a free oracle. |
| Parsing input you did not write (files, network, tags, playlists, scripts) | Fixtures **and** a fuzz target | It must never panic, hang, or allocate without bound, whatever the bytes. Seed the fuzzer with the fixtures. |
| Memory-unsafe code, FFI | Run the tests under a tool that detects undefined behavior (interpreter or sanitizer) | These bugs pass ordinary tests. |
| Lock-free, atomic, or concurrent code | A model checker over the interleavings, plus a stress run under a thread sanitizer | Races depend on schedules that never occur on a developer machine. |
| Real-time or hot paths | A benchmark with a number to compare; an allocation guard if the path must not allocate | A regression needs a number to be noticed. |
| Boundaries you cannot automate (devices, GUIs) | A fake at the seam for the logic; a manual check for the rest, **reported as still owed** | Say plainly what only a person can verify. |
| A bug | A failing test that reproduces it, written before the fix | The test is the proof the fix fixes it. |

Test the edges of every input: empty, one, the maximum, the minimum, past the end, and Unicode or non-UTF-8 where text is involved.

## 2. Build behavior test-first

One slice at a time: write one failing test at the interface where the behavior is observed, see it fail for the reason you expect, write just enough code to pass it, and repeat. Never write all the tests first: each slice shows what the next test should be.

A refactor adds no behavior, so its existing tests pass unchanged. Docs, configuration and what only a person can verify need no test first.

## 3. Measure the tests, not the lines

- **Mutation testing is the measure of test quality.** Coverage says a line ran; a surviving mutant says no test would notice if that line were wrong. Run it on the diff, not the whole tree. For each survivor decide which it is:
  - a missing test: write it;
  - a weak assertion (it checks that the code ran, not what it produced): strengthen it;
  - dead code: delete it;
  - an equivalent mutant: record why in the project's mutation config, with the reason.
- **Coverage is a floor, not a target.** Set a floor, hold it, and never write a test to move the number. Write a test to pin behavior and let the number follow. Pure-logic modules with no I/O can hold 100%.
- A surviving mutant in code you just wrote is a finding, not noise.

## 4. Keep tests trustworthy

- **Independent.** The expected value comes from the specification, a worked example or a known-good source, never from repeating the code's own calculation: such a test agrees with the code even when both are wrong.
- **Replace only what lies outside the system:** the network, the clock, a device, a service you do not run. Prefer a fake that behaves like the real thing to a mock that checks how it was called. Replacing your own modules ties the test to how the code is built, so it breaks on a refactor and passes on a bug.
- **Stand-ins match the real thing.** Base each on a recorded response or the current documentation, and give it the whole shape, not only the fields this test reads.
- **Deterministic.** Wait on an event or a channel with a generous timeout. A sleep that only paces input, or proves that nothing happens in a span of time, is fine. Seed any randomness. No retries. A test that fails one run in a hundred is failing.
- **Commit what the machines find:** shrunk property-test failures that exposed a defect in the code, crashing fuzz inputs (as a fixture plus a test), and the command that regenerates every fixture beside it.
- **Measure flakiness, do not assume it.** Run a new concurrent test many times, once idle and once under CPU load, and report the counts.

## 5. Report what ran

End the work by saying which techniques you ran, with their results, and which you could not run and why. "Mutation testing: 25 mutants, 21 caught, 4 unviable" is a report; "tests pass" is not.

## Languages

`references/rust.md` has the Rust tools and the exact commands, and `references/python.md` the Python ones. For another language, find the ecosystem's tool for each row of the table from its current documentation (do not recall it), confirm it works on a small case, and then add a `references/<language>.md` so the next session starts from something verified.
