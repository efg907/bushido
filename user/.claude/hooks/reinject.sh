#!/usr/bin/env bash
# SessionStart(compact): compaction is lossy. Restore what must survive it.
set -uo pipefail

echo "Bushido precedence: Correctness > Verifiability > Clarity > Simplicity > Performance. Done means \`just check\` passes."
inv="${CLAUDE_PROJECT_DIR:-$PWD}/.claude/invariants.md"
[[ -f $inv ]] && cat "$inv"
exit 0
