# shellcheck shell=bash
# Shared by the hooks. A hook that cannot do its job exits 2, which blocks the call and shows the
# reason to Claude: a guard that fails open would switch off unseen.

die() {
  printf 'bushido: %s\n' "$*" >&2
  exit 2
}

# Any failure nobody planned for also blocks: under `set -e` it would exit 1, which Claude Code
# treats as a non-blocking error, and the guard would fail open.
set -o errtrace
trap 'die "unexpected failure at line $LINENO of $(basename "$0"); the error is above"' ERR

command -v jq >/dev/null || die "jq is not installed, so the hook cannot read its input. Install it: \`brew install jq\` or your package manager's jq"

# Prints the field `$1` of the call's `tool_input` in the hook input on stdin, or "" when the
# call has no such field.
tool_input() {
  local value
  value=$(jq -er --arg key "$1" 'if (.tool_input | type) == "object" then .tool_input[$key] // "" else error("no tool_input object") end' 2>&1) ||
    die "hook input is not the JSON Claude Code documents for this tool ($value). Update bushido, or report it if Claude Code changed the hook protocol"
  printf '%s' "$value"
}

# Prints the project root to use for work in directory `$1`. The desktop app leaves
# CLAUDE_PROJECT_DIR on the main checkout while a session works in a worktree, so when `$1` is in
# another worktree of the project's repository, the root is the same place in that worktree.
project_root() {
  local root=${CLAUDE_PROJECT_DIR:-$PWD} common up
  if common=$(git -C "$root" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) &&
    [[ $(git -C "$1" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) == "$common" ]] &&
    [[ $(git -C "$1" rev-parse --show-toplevel) != "$(git -C "$root" rev-parse --show-toplevel)" ]]; then
    # Climbing from `$1` keeps its spelling, which --show-toplevel would lose to symlinks.
    up=$(git -C "$1" rev-parse --show-cdup)
    root=$(cd "$1/$up" && pwd)/$(git -C "$root" rev-parse --show-prefix)
    root=${root%/}
  fi
  printf '%s' "$root"
}

# Whether the justfile in directory `$1` has the recipe `$2`. A directory without a justfile of
# its own has no contract, whatever its parents hold. One with a justfile that `just` cannot run
# is an error, so the gate never switches off unseen.
has_recipe() {
  [[ -n $(find "$1" -maxdepth 1 \( -iname justfile -o -iname .justfile \) -print -quit) ]] || return 1
  command -v just >/dev/null ||
    die "$1 has a justfile, but \`just\` is not installed, so its gate cannot run. Install it: \`brew install just\` or \`cargo install just --locked\`"
  local summary recipe
  summary=$(cd "$1" && just --summary 2>/dev/null) ||
    die "the justfile in $1 does not parse, so its gate cannot run. Fix it: $(cd "$1" && just --summary 2>&1 >/dev/null)"
  for recipe in $summary; do
    [[ $recipe == "$2" ]] && return 0
  done
  return 1
}
