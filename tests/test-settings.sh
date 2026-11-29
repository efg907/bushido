#!/usr/bin/env bash
# Static invariants of the shipped layers and of this repository as a bushido project. The live
# behaviour is exercised by tests/probe.sh.
set -uo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
U=$here/crates/bushido/user/.claude
# shellcheck source=lib.sh
. "$(dirname "$0")/lib.sh"

# A `!` carve-out reaches only rules listed before it in the same list.
if jq -e '.permissions.deny | index("Read(.env.*)") < index("Read(!.env.example)")' "$U/settings.json" >/dev/null
then pass "Read(!.env.example) follows Read(.env.*) in deny"; else fail "carve-out must follow the rule it carves from"; fi

# ADR 0001
if jq -e '.sandbox.filesystem.allowWrite == ["~/.cargo"] and .sandbox.excludedCommands == ["gh *"]' "$U/settings.sandbox.json" >/dev/null
then pass "sandbox allows ~/.cargo writes and excludes gh"; else fail "sandbox settings drifted from ADR 0001"; fi

# This repository is its own first `bushido add`: no template drifted, and its commit rules are
# the ones it ships, unedited (ADR 0014, ADR 0020).
status=$(cargo run --quiet --locked -p bushido -- status "$here")
drift=$(grep -E '^ +(behind|diverged|untracked|missing) ' <<<"$status")
if [ -z "$drift" ]
then pass "bushido is a clean bushido project"
else fail "bushido's own templates drifted; reconcile each and \`bushido adopt\` it:"; echo "$drift"; fi
if grep -qE '^ +current +committed\.toml ' <<<"$status"
then pass "bushido checks its commits with the rules it ships"
else fail "committed.toml differs from crates/bushido/project/committed.toml; make them the same"; fi

# ADR 0020: this repository checks commits with the committed version it ships.
P=$here/crates/bushido/project
pin() { grep -A1 'crate-ci/committed' "$1" | grep 'rev:'; }
if [ -n "$(pin "$here/.pre-commit-config.yaml")" ] && [ "$(pin "$here/.pre-commit-config.yaml")" = "$(pin "$P/.pre-commit-config.yaml")" ]
then pass "committed is pinned to the same version here and in the project template"
else fail "the committed rev in .pre-commit-config.yaml and $P/.pre-commit-config.yaml differ; pin both to one"; fi
finish
