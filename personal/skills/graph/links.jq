# How some issues of one repository block each other, for graph.sh and details.sh.

# The links among these issues: `by` has the blockers of each one, and `above` every issue that
# blocks it, directly or through others, each read once, so a loop ends.
def links($repo): map(.number) as $numbers
  | (map({key: "\(.number)", value: [.blockedBy.nodes[] | select(.repository.nameWithOwner == $repo) | .number | select(IN($numbers[]))]}) | from_entries) as $by
  | {by: $by, above: ($by | map_values({seen: [], next: .}
      | until(.next == []; .seen += .next | .seen as $seen | .next = ([$by["\(.next[])"][]] | unique - $seen))
      | .seen))};

# The blockers of issue $n, less each one that another of them waits on, unless they wait on each other.
def shortest($links; $n): def waits_on($m): IN($m; $links.above["\(.)"][]);
  $links.by["\($n)"] as $direct
  | [$direct[] as $b | $b | select(any($direct[]; waits_on($b) and (. as $d | $b | waits_on($d) | not)) | not)];

# The open blockers of an issue that are not among $numbers, by name.
def others($repo; $numbers): [.blockedBy.nodes[] | select(.state == "OPEN" and (.repository.nameWithOwner != $repo or (.number | IN($numbers[]) | not)))
  | "\(.repository.nameWithOwner | if . == $repo then "" else . end)#\(.number)"];
