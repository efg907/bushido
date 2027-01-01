#!/usr/bin/env bash
# Refuse to publish private words: search what a branch would make public for the words this machine
# keeps in ~/.config/bushido/private-words, one per line, matched as plain text ignoring case.
# A line starting with `#` is a comment.
# Usage: private.sh BASE [TEXT-FILE...]   Reads the changes since BASE, removed lines and file names
# included, the commits' messages and authors, the branch name, and each TEXT-FILE.
# Prints each hit and exits 1, or exits 2 if it cannot tell.
set -euo pipefail

die() {
  printf 'private.sh: %s\n' "$*" >&2
  exit 2
}

(( $# >= 1 )) || die "usage: $0 BASE [TEXT-FILE...]"
base=$1
shift
list=${HOME:?}/.config/bushido/private-words
[[ -f $list && -r $list ]] || die "there is no readable list at $list, so nothing can be checked. Create it, one private word per line"
words=$(sed -e 's/\r$//' -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' "$list" | grep -v -e '^#' -e '^$') ||
  die "$list holds no words, so nothing can be checked"
git rev-parse --verify --quiet "$base^{commit}" >/dev/null || die "'$base' is not a commit here"
[[ -z $(git status --porcelain) ]] || die "there are uncommitted changes, which this would miss. Commit them first"
[[ -n $(git rev-list "$base..HEAD") ]] || die "there is no commit after '$base', so there is nothing to check"
for file; do [[ -f $file && -r $file ]] || die "cannot read '$file'"; done

found=0
search() { # search LABEL: print the lines of stdin that hold a private word
  local hits status=0
  hits=$(grep -aiF -e "$words") || status=$?
  (( status <= 1 )) || die "cannot search the $1"
  [[ -n $hits ]] || return 0
  found=1
  printf '%s:\n%s\n' "$1" "$hits"
}
# Every commit's own patch, not the sum: a word one commit adds and the next removes is still published.
# --cc shows what a merge commit adds of its own, which -p leaves out.
patches=$(git log --text --no-ext-diff --no-textconv --format= --cc "$base..HEAD") || die "cannot read the changes"
messages=$(git log --format='%an <%ae>%n%cn <%ce>%n%B' "$base..HEAD") || die "cannot read the commits"
search changes <<<"$patches"
search commits <<<"$messages"
search "branch name" <<<"$(git branch --show-current)"
for file; do
  text=$(<"$file")
  search "$file" <<<"$text"
done
exit "$found"
