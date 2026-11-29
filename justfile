set shell := ["bash", "-euo", "pipefail", "-c"]

check:
    prek run --all-files
    prek run --all-files --stage pre-push
    cargo fmt --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo package -p bushido --locked --allow-dirty --quiet

# ADR 0010
fix +files:
    prek run --files {{files}} >/dev/null || prek run --files {{files}}

test filter="":
    ./tests/test-settings.sh
    cargo nextest run --workspace --locked {{filter}}
    cargo test --doc --workspace --locked {{filter}}

probe:
    ./tests/probe.sh

mutants:
    cargo mutants -p bushido

fuzz seconds="60":
    mkdir -p fuzz/corpus/guard_bash && cd fuzz && cargo fuzz run guard_bash corpus/guard_bash seeds/guard_bash -- -max_total_time={{seconds}} -timeout=10
