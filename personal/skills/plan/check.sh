#!/usr/bin/env bash
# Check the plan of a Feature and its predecessors, the open Features that block it and theirs in
# turn, against the rules that let each Feature be built on its own: only Features block Features,
# only siblings block Tasks, and nothing blocks in a loop. Closed issues no longer block, so they
# break no rule.
# Usage: check.sh FEATURE   Prints one line per Feature, predecessors first, saying whether it is
# ready: open, labeled `ready` and split into Tasks. Exits 1 on a broken rule, 2 if it cannot tell.
set -euo pipefail

die() {
  printf 'check.sh: %s\n' "$*" >&2
  exit 2
}

[[ $# == 1 && $1 =~ ^[0-9]+$ ]] || die "usage: $0 FEATURE-ISSUE-NUMBER"
repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner) || die "gh cannot tell which GitHub repository this is (its error is above)"

# shellcheck disable=SC2016 # GraphQL variables, not shell
query='query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { issue(number: $number) {
  number title state issueType { name }
  labels(first: 100) { totalCount nodes { name } }
  blockedBy(first: 50) { totalCount nodes { number state issueType { name } repository { nameWithOwner } } }
  subIssues(first: 100) { totalCount nodes { number state
    blockedBy(first: 50) { totalCount nodes { number state parent { number } repository { nameWithOwner } } } } }
} } }'

# Follow open blockers breadth first, reading each Feature once.
features='[]' queue=$1 seen=' '
while [[ -n $queue ]]; do
  next=''
  for number in $queue; do
    [[ $seen != *" $number "* ]] || continue
    seen+="$number "
    issue=$(gh api graphql -f query="$query" -f owner="${repo%/*}" -f name="${repo#*/}" -F number="$number" | jq -e '.data.repository.issue') ||
      die "cannot read issue #$number in $repo (the error is above)"
    jq -e '[.. | objects | select(has("totalCount")) | .totalCount == (.nodes | length)] | all' <<<"$issue" >/dev/null ||
      die "#$number has more links than this reads in one query, so its plan cannot be checked. Split the Feature"
    features=$(jq --argjson issue "$issue" '. + [$issue]' <<<"$features")
    next+=" $(jq -r --arg repo "$repo" '.blockedBy.nodes[] | select(.state == "OPEN" and .issueType.name == "Feature" and .repository.nameWithOwner == $repo) | .number' <<<"$issue")"
  done
  queue=${next//[[:space:]]/ }
  [[ $queue == *[0-9]* ]] || queue=''
done

# shellcheck disable=SC2016 # a jq program, not shell
report=$(jq --arg repo "$repo" '
  def open: map(select(.state == "OPEN"));
  # Takes [{number, by: [number]}]. Returns the numbers, blockers first, and those left in a loop.
  def order:
    {left: ., done: []}
    | until(. as $s | all(.left[]; any(.by[]; IN($s.left[].number)));
        . as $s | (.left | map(select(any(.by[]; IN($s.left[].number)) | not))) as $free
        | .done += ($free | map(.number) | sort) | .left -= $free)
    # What only waits on a loop is not in it.
    | until(. as $s | all(.left[]; .number as $n | any($s.left[].by[]; . == $n));
        . as $s | .left |= map(select(.number as $n | any($s.left[].by[]; . == $n))))
    | {done, loop: (.left | map(.number) | sort)};
  def hashes: map("#\(.)") | join(", ");
  def foreign: .repository.nameWithOwner != $repo;
  . as $features
  | (map({number, by: [.blockedBy.nodes | open[] | .number]}) | order) as $order
  | {
      broken: ([
        (.[] | select(.issueType.name != "Feature") | "#\(.number) is not a Feature. Plan the Feature it belongs to, or make it one."),
        (.[] | .number as $f | .blockedBy.nodes | open[]
          | if foreign then "Feature #\($f) is blocked by #\(.number) in another repository, \(.repository.nameWithOwner), which this plan cannot order."
            elif .issueType.name != "Feature" then "Feature #\($f) is blocked by #\(.number), which is not a Feature. Block it on the Feature that #\(.number) belongs to, or make #\(.number) one."
            else empty end),
        (.[] | .number as $f | .subIssues.nodes | open[] | .number as $t | .blockedBy.nodes | open[]
          | select(foreign or .parent.number != $f)
          | "#\($t) in Feature #\($f) is blocked by #\(.number), which is not its sibling. Block one Feature on the other instead, or move a Task so that both are in the later one."),
        (select($order.loop != []) | "Features block each other in a loop: \($order.loop | hashes). Move the Task that points backwards into the later Feature, or merge them."),
        (.[] | .number as $f | (.subIssues.nodes | open | map({number, by: [.blockedBy.nodes | open[] | .number]}) | order).loop
          | select(. != []) | "Tasks in Feature #\($f) block each other in a loop: \(hashes).")
      ]),
      lines: [$order.done[] as $n | $features[] | select(.number == $n)
        | (.state == "OPEN" and any(.labels.nodes[]; .name == "ready") and .subIssues.totalCount > 0) as $ready
        | "#\(.number) \(if $ready then "ready" else "not ready" end): \(.title)"]
    }' <<<"$features") || die "cannot check the plan (the error is above)"

if [[ $(jq '.broken | length' <<<"$report") != 0 ]]; then
  jq -r '.broken[]' <<<"$report" >&2
  exit 1
fi
jq -r '.lines[]' <<<"$report"
