#!/usr/bin/env bash
# Stop: a turn that changed code isn't done until `just check` passes.
# Skips turns with no working-tree changes, and re-entry, to avoid loops.
set -uo pipefail

input=$(cat)
[[ $(jq -r '.stop_hook_active' <<<"$input") == true ]] && exit 0

cd "${CLAUDE_PROJECT_DIR:-$PWD}" || exit 0
just --summary 2>/dev/null | tr ' ' '\n' | grep -qx check || exit 0
[[ -z $(git status --porcelain 2>/dev/null) ]] && exit 0

if ! out=$(just check 2>&1); then
  printf 'just check failed. The change is not done. Fix the cause, not the test:\n%s\n' \
    "$(tail -n 60 <<<"$out")" >&2
  exit 2
fi
exit 0
