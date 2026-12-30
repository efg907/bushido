#!/usr/bin/env bash
# Protect a GitHub repository's default branch: changes land only as squash-merged pull requests
# whose required checks pass, history stays linear, and every commit on it is signed. Squash is
# the only merge method, and the squash commit takes the pull request's title and body.
# Usage: protect.sh OWNER/REPO REQUIRED-CHECK...   Re-running it updates the same ruleset.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
if (($# < 2)); then
  echo "usage: $0 OWNER/REPO REQUIRED-CHECK... (each check as its CI job names it, e.g. 'check (ubuntu-latest)')" >&2
  exit 2
fi
repo=$1
shift

gh api --method PATCH "repos/$repo" \
  -F allow_squash_merge=true -F allow_merge_commit=false -F allow_rebase_merge=false \
  -f squash_merge_commit_title=PR_TITLE -f squash_merge_commit_message=PR_BODY \
  -F delete_branch_on_merge=true >/dev/null

# 15368 is the GitHub Actions app: only its runs can satisfy a required check.
checks=$(printf '%s\n' "$@" | jq -R '{context: ., integration_id: 15368}' | jq -s .)
ruleset=$(jq --argjson checks "$checks" \
  '(.rules[] | select(.type == "required_status_checks") | .parameters.required_status_checks) = $checks' \
  "$here/ruleset.json")
id=$(gh api "repos/$repo/rulesets" --jq '.[] | select(.name == "main") | .id')
if [[ -n $id ]]; then
  gh api --method PUT "repos/$repo/rulesets/$id" --input - <<<"$ruleset" >/dev/null
else
  gh api --method POST "repos/$repo/rulesets" --input - <<<"$ruleset" >/dev/null
fi
echo "$repo: the default branch takes only squash-merged pull requests, signed, with these checks passing: $*"
