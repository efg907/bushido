#!/usr/bin/env bash
# Fast-forward the main checkout to the remote's default branch, from it or from any of its
# worktrees. Worktrees start from origin's branch, so only what reads the checkout itself, such as
# a planning session, sees it go stale.
# Usage: sync.sh   Exits 1, leaving the checkout as it was, if it cannot be fast-forwarded.
set -euo pipefail

die() {
  printf 'sync.sh: %s\n' "$*" >&2
  exit 1
}

main=$(git worktree list --porcelain | sed -n '1s/^worktree //p') && [[ -n $main ]] || die "this is not a git repository"
cd "$main" || die "cannot enter the main checkout $main"
git fetch --quiet origin || die "cannot fetch origin (the error is above)"
base=$(git symbolic-ref --quiet --short refs/remotes/origin/HEAD) || die "git does not know origin's default branch. Run \`git -C $main remote set-head origin --auto\`"
on=$(git branch --show-current)
[[ $on == "${base#origin/}" ]] || die "the main checkout $main is on '${on:-a detached HEAD}', not '${base#origin/}', so it was left alone"
git merge --ff-only --quiet "$base" || die "$main cannot be fast-forwarded to $base (the error is above): it has commits of its own, or changes in the way"
echo "$main is at $base, $(git rev-parse --short HEAD)"
