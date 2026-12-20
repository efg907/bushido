set shell := ["bash", "-euo", "pipefail", "-c"]
set positional-arguments

check:
    prek run --all-files
    ./tests/hooks.sh

# prek exits non-zero when a hook rewrites a file; the second run reports what is still broken.
fix +files:
    prek run --files "$@" >/dev/null || prek run --files "$@"

test:
    ./tests/hooks.sh

# The ruleset and merge settings this repository runs under; safe to re-run.
protect:
    plugin/skills/init/github/protect.sh efg907/bushido "check (ubuntu-latest)" "check (macos-latest)" title

probe:
    ./tests/probe.sh
