#!/usr/bin/env bash
# Draw how a repository's Features block each other, by milestone, as one HTML page: the open ones,
# and those that are done, which the page can hide.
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
  issues(first: 100, after: $endCursor, filterBy: {type: "Feature"}) { pageInfo { hasNextPage endCursor } nodes {
    number title url state stateReason issueType { name } milestone { number title }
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
  | ($features | map(select(.state == "OPEN"))) as $open
  | ($features | map(select(.stateReason == "COMPLETED"))) as $done
  | ($open | map(select(any(.labels.nodes[]; .name == "ready") and .subIssuesSummary.total > 0) | .number)) as $planned
  # The links among some Features: `by` has the blockers of each one, and `above` every Feature that
  # blocks it, directly or through others, each read once, so a loop ends.
  | def links: map(.number) as $numbers
      | (map({key: "\(.number)", value: [.blockedBy.nodes[] | select(.repository.nameWithOwner == $repo) | .number | select(IN($numbers[]))]}) | from_entries) as $by
      | {by: $by, above: ($by | map_values({seen: [], next: .}
          | until(.next == []; .seen += .next | .seen as $seen | .next = ([$by["\(.next[])"][]] | unique - $seen))
          | .seen))};
  # Leave out a blocker that another one waits on, unless they wait on each other.
  def shortest($links; $n): def waits_on($m): IN($m; $links.above["\(.)"][]);
    $links.by["\($n)"] as $direct
    | [$direct[] as $b | $b | select(any($direct[]; waits_on($b) and (. as $d | $b | waits_on($d) | not)) | not)];
  ($open | links) as $now | ($open + $done | links) as $all
  | def common: {number, title, url, milestone, done: .subIssuesSummary.completed, total: .subIssuesSummary.total, byAll: shortest($all; .number)};
  {repo: $repo, at: $at, features: ($open | sort_by(.number) | map(.number as $n | $now.above["\($n)"] as $above | common + {
    loop: IN($n; $above[]),
    by: shortest($now; $n),
    direct: $now.by["\($n)"],
    other: [.blockedBy.nodes[] | select(.state == "OPEN" and (.repository.nameWithOwner != $repo or (.number | IN($open[].number) | not)))
      | "\(.repository.nameWithOwner | if . == $repo then "" else . end)#\(.number)"],
    state: (if .subIssuesSummary.completed > 0 then "active" elif IN($n; $planned[]) then "ready" else "design" end),
    blocked: any(.blockedBy.nodes[]; .state == "OPEN")}
    # A design can be planned while it is blocked, once every open Feature it waits on is planned.
    | .plannable = (.state == "design" and $above - $planned == [] and .other == []))),
  done: ($done | sort_by(.number) | map(common + {loop: false, by: [], direct: [], other: [], state: "done", blocked: false, plannable: false}))}' <<<"$pages") || die "cannot work out the graph of $repo (the error is above)"

# The page holds the data in a script element, which `</` in a title could close.
page=$(<"$(dirname "$0")/page.html")
printf '%s\n' "${page%%@DATA@*}${data//</\\u003c}${page#*@DATA@}" >"$1" || die "cannot write $1 (the error is above)"
