#!/usr/bin/env bash
# SessionStart, compaction included: put the principles in Claude's context.
set -euo pipefail
# shellcheck source=lib.sh
. "$(dirname "$0")/lib.sh"
cat "$(dirname "$0")/../principles.md"
