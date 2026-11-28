set shell := ["bash", "-euo", "pipefail", "-c"]

check:
    prek run --all-files
    prek run --all-files --stage pre-push

fix +files:
    prek run --files {{files}} >/dev/null || prek run --files {{files}}

test:
    ./tests/test-hooks.sh
    ./tests/test-installer.sh
    ./tests/test-settings.sh

probe:
    ./tests/probe.sh
