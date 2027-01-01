#!/usr/bin/env bash
# PostToolUse(Edit|Write): run `just fix <file>` on a file in the project, and send a failure back
# to Claude.
set -euo pipefail
# shellcheck source=lib.sh
. "$(dirname "$0")/lib.sh"

input=$(cat)
file=$(tool_input file_path <<<"$input") || exit 2
root=$(project_root "$(dirname "$file")")
[[ $file == "$root"/* ]] || exit 0
has_recipe "$root" fix || exit 0

# A failing recipe is an answer, not a failure of the hook.
if ! output=$(trap - ERR; cd "$root" && just fix "$file" 2>&1); then
  printf 'just fix %s failed. Resolve before continuing:\n%s\n' "$file" "$(tail -n 40 <<<"$output")" >&2
  exit 2
fi
