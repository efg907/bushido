#!/usr/bin/env bash
# PostToolUse(Edit|Write): fast, per-file feedback via the project's `just fix` recipe.
# No-op in projects without the contract. Exit 2 sends the failure back to Claude.
set -uo pipefail

path=$(jq -r '.tool_input.file_path // empty')
cd "${CLAUDE_PROJECT_DIR:-$PWD}" || exit 0
[[ -n $path ]] && just --summary 2>/dev/null | tr ' ' '\n' | grep -qx fix || exit 0

if ! out=$(just fix "$path" 2>&1); then
  printf 'just fix %s failed. Resolve before continuing:\n%s\n' "$path" "$(tail -n 40 <<<"$out")" >&2
  exit 2
fi
exit 0
