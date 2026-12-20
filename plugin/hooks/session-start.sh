#!/usr/bin/env bash
# SessionStart, compaction included: put the principles in Claude's context.
set -euo pipefail
cat "$(dirname "$0")/../principles.md"
