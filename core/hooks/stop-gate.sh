#!/usr/bin/env bash
# Stop: keep Claude working until `just check` passes. The gate runs only on a tree whose content
# it has not checked yet: a read-only turn and a commit of a green tree cost nothing, and a tree
# that failed and has not changed since lets Claude stop, since running it again would only loop.
set -euo pipefail
# shellcheck source=lib.sh
. "$(dirname "$0")/lib.sh"

input=$(cat)
cwd=$(jq -er 'if type == "object" and (.cwd | type | . == "string" or . == "null") then .cwd // "" else error("not an object with a string cwd") end' <<<"$input" 2>&1) ||
  die "hook input is not the JSON object Claude Code documents for Stop ($cwd). Update bushido, or report it if Claude Code changed the hook protocol"
root=$(project_root "${cwd:-$PWD}")
cd "$root"
has_recipe . check || exit 0

tree='' state='' green=''
if git rev-parse --git-dir >/dev/null 2>&1; then
  # One record for each project in the repository.
  below=$(git rev-parse --show-prefix)
  state=$(git rev-parse --path-format=absolute --git-path "bushido-gate${below//\//%}")
  scratch=$(mktemp -d)
  trap 'rm -rf "$scratch"' EXIT
  index=$(git rev-parse --path-format=absolute --git-path index)
  if [[ -f $index ]]; then cp "$index" "$scratch/index"; fi
  GIT_INDEX_FILE=$scratch/index git add -A ||
    die "could not hash the work tree, so the gate cannot tell what changed (git add failed above)"
  tree=$(GIT_INDEX_FILE=$scratch/index git write-tree) ||
    die "could not hash the work tree, so the gate cannot tell what changed (git write-tree failed above)"
  # A clean checkout of a commit that origin's default branch holds has nothing of Claude's to fix,
  # and `just check` may refuse that branch by name.
  if git rev-parse --quiet --verify 'refs/remotes/origin/HEAD^{commit}' >/dev/null &&
    git merge-base --is-ancestor HEAD refs/remotes/origin/HEAD &&
    [[ $tree == "$(git rev-parse 'HEAD^{tree}')" ]]; then
    exit 0
  fi
  if [[ -f $state ]]; then
    green=$(sed -n 's/^green //p' "$state")
    grep -qxF "green $tree" "$state" && exit 0
    if grep -qxF "red $tree" "$state"; then
      jq -n '{systemMessage: "bushido: just check still fails on this tree. Claude stopped without changing it."}'
      exit 0
    fi
  fi
fi

# A failing recipe is an answer, not a failure of the hook.
if output=$(trap - ERR; just check 2>&1); then
  [[ -z $state ]] || printf 'green %s\n' "$tree" >"$state"
  exit 0
fi
[[ -z $state ]] || printf 'green %s\nred %s\n' "$green" "$tree" >"$state"
printf 'just check failed. The change is not done. Fix the cause, not the test:\n%s\n' "$(tail -n 60 <<<"$output")" >&2
exit 2
