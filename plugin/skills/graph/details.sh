#!/usr/bin/env bash
# Print one Feature's description and its Tasks, with how they block each other, as JSON.
# Usage: details.sh NUMBER   Run it in a clone. Exits 2, printing nothing, if it cannot read
# every Task and link.
set -euo pipefail

die() {
  printf 'details.sh: %s\n' "$*" >&2
  exit 2
}

[[ $# == 1 && $1 =~ ^[1-9][0-9]*$ ]] || die "usage: $0 NUMBER"
repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner) || die "gh cannot tell which GitHub repository this is (its error is above)"

# shellcheck disable=SC2016 # GraphQL variables, not shell
query='query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { issue(number: $number) {
  issueType { name } bodyHTML
  subIssues(first: 100) { totalCount nodes {
    number title url state stateReason bodyHTML issueType { name } repository { nameWithOwner }
    labels(first: 100) { totalCount nodes { name } }
    blockedBy(first: 50) { totalCount nodes { number state repository { nameWithOwner } } }
} } } } }'
answer=$(gh api graphql -f query="$query" -f owner="${repo%/*}" -f name="${repo#*/}" -F number="$1") || die "cannot read issue #$1 of $repo (the error is above)"

# shellcheck disable=SC2016 # a jq program, not shell
jq -ce -L "$(dirname "$0")" --arg repo "$repo" 'include "links";
  .data.repository.issue
  | if .issueType.name != "Feature" then error("it is not a Feature") else . end
  | .subIssues.nodes as $tasks
  | if .subIssues.totalCount != ($tasks | length) then error("it has more Tasks than this reads in one query") else . end
  | [$tasks[] | select(any(.labels, .blockedBy; .totalCount != (.nodes | length))) | "#\(.number)"] as $cut
  | if $cut != [] then error("more links or labels than this reads in one query: \($cut | join(", "))") else . end
  | [$tasks[] | .repository.nameWithOwner as $home | select($home != $repo) | "\($home)#\(.number)"] as $away
  | if $away != [] then error("Tasks in another repository: \($away | join(", "))") else . end
  | def dropped: .state == "CLOSED" and .stateReason != "COMPLETED";
  # A Task closed without being done takes no part in the order of the rest.
  ($tasks | map(select(dropped | not)) | links($repo)) as $links
  | {body: .bodyHTML, tasks: ($tasks | map({number, title, url, body: .bodyHTML, type: .issueType.name,
      human: any(.labels.nodes[]; .name == "human"),
      by: (if dropped then [] else shortest($links; .number) end),
      other: others($repo; [$tasks[].number]),
      state: (if dropped then "dropped" elif .state == "CLOSED" then "done" elif any(.blockedBy.nodes[]; .state == "OPEN") then "waiting" else "next" end)}))}' <<<"$answer" || die "cannot work out the details of #$1 in $repo (the error is above)"
