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

probe:
    ./tests/probe.sh
