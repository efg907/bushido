#!/usr/bin/env bash
# PreToolUse(Edit|Write): ask before an edit weakens the oracle. In a test, that is a line removed
# or changed, or a skip marker added: new tests and new assertions are free. In a gate file, it is
# any change.
set -euo pipefail
# shellcheck source=lib.sh
. "$(dirname "$0")/lib.sh"

input=$(cat)
file=$(tool_input file_path <<<"$input") || exit 2
[[ -f $file ]] || exit 0
root=${CLAUDE_PROJECT_DIR:-$PWD}
relative=${file#"$root"/}

case $relative in *.md) exit 0 ;; esac
gate='(^|/)\.?justfile$|^\.github/workflows/|(^|/)(\.pre-commit-config\.yaml|deny\.toml|\.?clippy\.toml|\.?rustfmt\.toml|\.cargo/mutants\.toml|\.claude/settings(\.local)?\.json)$'
tests='(^|/)(tests?|__tests__|spec)/|(^|/)tests\.rs$|_test\.[^/]+$|\.(test|spec)\.[^/]+$|(^|/)(test_[^/]+|conftest)\.py$'
shopt -s nocasematch
if [[ $relative =~ $gate ]]; then
  scope='gate'
elif [[ $relative =~ $tests ]]; then
  scope='test'
elif [[ $relative == *.rs ]]; then
  scope='inline' # the file's `#[cfg(test)]` and what follows it
else
  exit 0
fi
shopt -u nocasematch

# shellcheck disable=SC2016 # a jq program, not shell
program='
  def lines: split("\n") | map(gsub("^\\s+|\\s+$"; "")) | map(select(. != ""));
  # Lines that switch tests off, or focus on some and so switch off the rest.
  def skips: lines | map(select(test("^#\\[ignore|^#!?\\[cfg\\((?!test\\))|@pytest\\.mark\\.(skip|xfail)|@unittest\\.skip|\\b(it|test|describe)\\.(skip|only)\\(|^[xf](it|describe)\\(|t\\.Skip\\("))) | length;
  # Whether a line of $before is missing from $after, counting repeats, or $after adds a skip.
  def weakens($before; $after):
    ($after | lines | group_by(.) | map({key: .[0], value: length}) | from_entries) as $kept
    | any($before | lines | group_by(.)[]; length > ($kept[.[0]] // 0))
      or ($after | skips) > ($before | skips);
  "#[cfg(test)]" as $marker
  | .tool_input as $call
  | (if $scope == "inline" then
      ($current | split($marker)) as $parts
      | if ($parts | length) > 1 then $marker + ($parts[1:] | join($marker)) else "" end
    else $current end) as $region
  | if $scope == "gate" then true
    elif $call | has("content") then weakens($region; $call.content)
    else
      ($call.old_string // "") as $old
      | (($region | contains($old)) or ($old | contains($marker)))
        and weakens($old; $call.new_string // "")
    end'
if ! removes=$(jq -r --rawfile current "$file" --arg scope "$scope" "$program" <<<"$input" 2>&1); then
  die "could not compare the edit with $file ($removes). Check that the hook input is an Edit or Write call and the file is readable"
fi

[[ $removes == true ]] || exit 0
if [[ $scope == gate ]]; then
  reason="Changes the gate ($relative). State why the gate is wrong."
else
  reason="Weakens the oracle ($relative): removes or changes a line of a test, or adds a skip. State why the existing assertion is wrong."
fi
jq -n --arg reason "$reason" '{hookSpecificOutput: {
  hookEventName: "PreToolUse",
  permissionDecision: "ask",
  permissionDecisionReason: $reason
}}'
