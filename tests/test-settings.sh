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
finish
