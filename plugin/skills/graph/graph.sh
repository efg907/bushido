#!/usr/bin/env bash
# Draw how a repository's open Features block each other, by milestone, as one HTML page.
# Usage: graph.sh OUTPUT.html   Run it in a clone. Exits 2, writing nothing, if it cannot read
# every Feature and link.
set -euo pipefail

die() {
  printf 'graph.sh: %s\n' "$*" >&2
  exit 2
}

[[ $# == 1 ]] || die "usage: $0 OUTPUT.html"
repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner) || die "gh cannot tell which GitHub repository this is (its error is above)"

# shellcheck disable=SC2016 # GraphQL variables, not shell
query='query($owner: String!, $name: String!, $endCursor: String) { repository(owner: $owner, name: $name) {
  issues(first: 100, after: $endCursor, states: OPEN) { pageInfo { hasNextPage endCursor } nodes {
    number title url issueType { name } milestone { number title }
    labels(first: 100) { totalCount nodes { name } }
    subIssuesSummary { completed total }
    blockedBy(first: 50) { totalCount nodes { number state repository { nameWithOwner } } }
} } } }'
pages=$(gh api graphql --paginate --slurp -f query="$query" -f owner="${repo%/*}" -f name="${repo#*/}") || die "cannot read the issues of $repo (the error is above)"

# shellcheck disable=SC2016 # a jq program, not shell
data=$(jq -ce --arg repo "$repo" --arg at "$(date '+%Y-%m-%d %H:%M')" '
  [.[].data.repository.issues.nodes[] | select(.issueType.name == "Feature")] as $features
  | [$features[] | select(any(.labels, .blockedBy; .totalCount != (.nodes | length))) | "#\(.number)"] as $cut
  | if $cut != [] then error("more links or labels than this reads in one query: \($cut | join(", "))") else . end
  | ($features | map(.number)) as $numbers
  | ($features | map(select(any(.labels.nodes[]; .name == "ready") and .subIssuesSummary.total > 0) | .number)) as $planned
  | def drawn: .repository.nameWithOwner == $repo and IN(.number; $numbers[]);
  ($features | map({key: "\(.number)", value: [.blockedBy.nodes[] | select(drawn) | .number]}) | from_entries) as $by
  # Every Feature that blocks this one, directly or through others, each read once, so a loop ends.
  | def above: {seen: [], next: $by["\(.)"]}
      | until(.next == []; .seen += .next | .seen as $seen | .next = ([$by["\(.next[])"][]] | unique - $seen))
      | .seen;
  ($numbers | map({key: "\(.)", value: above}) | from_entries) as $above
  | def waits_on($n): IN($n; $above["\(.)"][]);
  {repo: $repo, at: $at, features: ($features | sort_by(.number) | map(.number as $n | $by["\($n)"] as $direct | {
    number, title, url, milestone, done: .subIssuesSummary.completed, total: .subIssuesSummary.total,
    loop: ($n | waits_on($n)),
    # Leave out a blocker that another one waits on, unless they wait on each other.
    by: [$direct[] as $b | $b | select(any($direct[]; waits_on($b) and (. as $d | $b | waits_on($d) | not)) | not)],
    other: [.blockedBy.nodes[] | select(.state == "OPEN" and (drawn | not)) | "\(.repository.nameWithOwner | if . == $repo then "" else . end)#\(.number)"],
    # free: needs a plan and can have one now, since every open Feature it waits on is planned.
    state: (if .subIssuesSummary.completed > 0 then "started"
      elif IN($n; $planned[]) then if any(.blockedBy.nodes[]; .state == "OPEN") then "planned" else "ready" end
      elif all(.blockedBy.nodes[]; .state != "OPEN" or drawn) and $above["\($n)"] - $planned == [] then "free"
      else "blocked" end)}))}' <<<"$pages") || die "cannot work out the graph of $repo (the error is above)"

# The page holds the data in a script element, which `</` in a title could close.
page=$(<"$(dirname "$0")/page.html")
printf '%s\n' "${page%%@DATA@*}${data//</\\u003c}${page#*@DATA@}" >"$1" || die "cannot write $1 (the error is above)"
