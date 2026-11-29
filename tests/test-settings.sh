#!/usr/bin/env bash
# Static invariants of the shipped settings. The live behaviour is exercised by tests/probe.sh.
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

# ADR 0020: this repository checks commits with the rules and the committed version it ships.
P=$here/crates/bushido/project
rules() { grep -v '^#' "$1"; }
if diff <(rules "$here/committed.toml") <(rules "$P/committed.toml") >/dev/null
then pass "committed.toml matches the one projects get"; else fail "committed.toml and $P/committed.toml differ; make them the same"; fi
pin() { grep -A1 'crate-ci/committed' "$1" | grep 'rev:'; }
if [ -n "$(pin "$here/.pre-commit-config.yaml")" ] && [ "$(pin "$here/.pre-commit-config.yaml")" = "$(pin "$P/.pre-commit-config.yaml")" ]
then pass "committed is pinned to the same version here and in the project template"
else fail "the committed rev in .pre-commit-config.yaml and $P/.pre-commit-config.yaml differ; pin both to one"; fi
finish
