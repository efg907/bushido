#!/usr/bin/env bash
# PreToolUse(Edit|Write): ask before an edit weakens the oracle. guard_oracle.py decides. This finds
# the file and its project for it, and refuses when Python is missing, too old or crashes, which
# Claude Code would take for a yes.
set -euo pipefail
# shellcheck source=lib.sh
. "$(dirname "$0")/lib.sh"

input=$(cat)
file=$(tool_input file_path <<<"$input") || exit 2
[[ -f $file ]] || exit 0
root=$(project_root "$(dirname "$file")")

command -v python3 >/dev/null || die "python3 is not installed, so the test guard cannot run. Install it: \`brew install python\` or your package manager's"
status=0
python3 -I "$(dirname "$0")/guard_oracle.py" "$root" "$file" <<<"$input" || status=$?
case $status in
  0 | 2) exit "$status" ;;
  *) die "the test guard crashed (the error is above) under $(python3 --version 2>&1). It is written for the latest Python: update an older one with \`brew upgrade python\`" ;;
esac
