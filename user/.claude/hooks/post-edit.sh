#!/usr/bin/env bash
# ADR 0004
set -uo pipefail

path=$(jq -r '.tool_input.file_path // empty')
root=${CLAUDE_PROJECT_DIR:-$PWD}
[[ $path == "$root"/* ]] || exit 0
cd "$root" || exit 0
[[ -n $path ]] && just --summary 2>/dev/null | tr ' ' '\n' | grep -qx fix || exit 0

if ! out=$(just fix "$path" 2>&1); then
  printf 'just fix %s failed. Resolve before continuing:\n%s\n' "$path" "$(tail -n 40 <<<"$out")" >&2
  exit 2
fi
exit 0
