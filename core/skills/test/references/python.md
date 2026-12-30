# Testing in Python

These tools were run on a small project, not on a real workspace: a `src` layout with `pytest` 9.2.0, `hypothesis` 6.170.23, `coverage` 7.17.5 with `pytest-cov` 7.1.0, `mutmut` 3.9.0, `pytest-benchmark` 5.3.1, `syrupy` 7.0.3 and `atheris` 3.0.0, on CPython 3.13 and 3.14 on macOS with `uv` 0.13.8. Check a tool's current version and flags with `uv pip install <tool>`, `<tool> --help`, or its documentation before relying on them.

| Technique | Tool | Notes |
| --- | --- | --- |
| Test runner | `uv run pytest` | Configure in `pyproject.toml` under `[tool.pytest.ini_options]`: `testpaths = ["tests"]`, and `pythonpath = ["src"]` for a `src` layout. Use the `tmp_path` fixture for files. |
| Property tests | `hypothesis` | `@given` with `strategies`. Pin a shrunk failure that exposed a defect with `@example(...)`. Delete one that only exposed a bad test. |
| Fixtures | `syrupy` | A `snapshot` argument: `assert value == snapshot`. `pytest --snapshot-update` writes `tests/__snapshots__/`, which is committed. Put the regenerating command in a `README.md` next to them. |
| Fuzzing | `atheris` (libFuzzer) | CPython 3.13 or older: it refuses 3.14. Apple Clang has no libFuzzer, so on macOS build it against Homebrew LLVM in a venv of its own: `CLANG_BIN=$(brew --prefix llvm)/bin/clang uv pip install atheris`. The target calls `atheris.instrument_imports()` around the import, `atheris.Setup(sys.argv, one_input)` and `atheris.Fuzz()`, turns the bytes into input with `atheris.FuzzedDataProvider`, and catches only the exceptions the code documents. Run `python fuzz/<target>.py <corpus> <seed-dir> -max_total_time=<s> -timeout=10`. |
| Mutation testing | `mutmut` | Configure `source_paths` and `pytest_add_cli_args_test_selection` in `[tool.mutmut]`: `paths_to_mutate` and `tests_dir` still work but warn. `mutmut run`, then `mutmut results` and `mutmut show <name>` for each survivor. There is no diff mode: limit a run to a function with `mutmut run 'pkg.x_func*'`. Add `mutants/` to `.gitignore`. |
| Coverage | `pytest-cov` | `pytest --cov=<pkg> --cov-branch --cov-report=term-missing --cov-fail-under=<floor>`, and `100` for pure-logic modules. |
| Undefined behavior | `python -X dev -W error -m pytest` | Pure Python cannot have undefined behavior; this turns on the interpreter's development checks and makes warnings fail. A native extension needs a sanitizer build of the extension, which was not tried. |
| Interleavings | threads on a free-threaded build | No model checker was confirmed. Install the build with `uv python install 3.14t` and make a venv with `uv venv --python 3.14t`. Without the GIL an unsynchronised counter lost 84% of 1.6 million increments in one run, and `PYTHON_GIL=1` hid it entirely, so never run the stress with the GIL on. Run a new concurrent test many times, idle and under CPU load, and report the counts. |
| Allocation | `tracemalloc` | Python allocates on almost every operation, so a no-allocation guard means nothing. Use it to find leaks: take a snapshot, repeat the call many times, take another, and assert the growth from `compare_to(before, "lineno")` stays bounded. |
| Benchmarks | `pytest-benchmark` | A `benchmark` fixture: `benchmark(lambda: f(x))`. `pytest --benchmark-only` runs only benchmarks and `--benchmark-json=<file>` records them. Run in CI where a number is compared, and by hand where it depends on the disk. |

A linter and a type checker catch what a machine can check; none of these replace judgment about which invariant to state.
