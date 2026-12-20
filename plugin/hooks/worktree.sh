#!/usr/bin/env bash
# WorktreeCreate: cut each task's worktree from the main checkout once it is fast-forwarded to the
# remote's default branch, so a task never starts from a stale main. The worktree sits beside the
# checkout, in `<repo>-worktrees/<name>`, on a new branch `<name>`. A project whose justfile has a
# `setup-worktree` recipe gets it run inside the new worktree, given the main checkout's path (to
# reuse its build cache, say). Claude Code reads the last line of stdout as the worktree's path, so
# everything else goes to stderr.
set -euo pipefail
# shellcheck source=lib.sh
. "$(dirname "$0")/lib.sh"

input=$(cat)
name=$(jq -er 'if type == "object" and (.name | type) == "string" and .name != "" then .name else error("no name") end' <<<"$input" 2>&1) ||
  die "WorktreeCreate input has no worktree name ($name). Update bushido, or report it if Claude Code changed the hook protocol"
git check-ref-format --branch "$name" >/dev/null 2>&1 ||
  die "'$name' is not a valid branch name, so no worktree was cut. Name the worktree with letters, digits and dashes"

cd "${CLAUDE_PROJECT_DIR:-$PWD}"
common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null) ||
  die "$PWD is not in a git repository, so there is no main checkout to cut a worktree from"
main=$(dirname "$common")
cd "$main"

if git remote get-url origin >/dev/null 2>&1; then
  git fetch --quiet origin >&2 || die "git fetch origin failed in $main (output above), so main cannot be brought up to date. Fix the remote or the network, then retry"
  base=$(git symbolic-ref --quiet --short refs/remotes/origin/HEAD 2>/dev/null) || base=origin/main
  base=${base#origin/}
else
  base=$(git branch --show-current)
  [[ -n $base ]] || die "the main checkout $main has no origin remote and is on a detached HEAD, so there is no branch to cut a worktree from. Switch it to its main branch"
fi
on=$(git branch --show-current)
[[ $on == "$base" ]] ||
  die "the main checkout $main is on '${on:-a detached HEAD}', not '$base'. Switch it back with \`git -C $main switch $base\`, and do branch work in worktrees"
[[ -z $(git status --porcelain) ]] ||
  die "the main checkout $main has uncommitted changes, so it cannot be fast-forwarded. Commit them on a branch or stash them there, then retry"
if git remote get-url origin >/dev/null 2>&1; then
  git merge --ff-only --quiet "origin/$base" >&2 ||
    die "$base in $main has commits that origin/$base lacks, so it cannot be fast-forwarded. Move them to a branch, then \`git -C $main reset --keep origin/$base\`"
fi

tree=$(dirname "$main")/$(basename "$main")-worktrees/$name
git worktree add --quiet -b "$name" "$tree" "$base" >&2 ||
  die "git worktree add failed (output above). If branch '$name' or $tree already exists, remove it or pick another name"
if has_recipe "$tree" setup-worktree; then
  (cd "$tree" && just setup-worktree "$main") >&2 ||
    die "just setup-worktree failed in $tree (output above). Fix the recipe, then remove the worktree with \`git -C $main worktree remove --force $tree\` and retry"
fi
echo "$tree"
