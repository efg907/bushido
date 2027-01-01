#!/usr/bin/env bash
# PreToolUse(Edit|Write): ask before an edit weakens the oracle. In a test, that is a line removed
# or changed, or a skip marker added: new tests and new assertions are free. In a gate file, it is
# any change. A project lists more test paths in `.claude/oracle-paths`, one extended regular
# expression per line, matched case-insensitively against the path from the project root; `#`
# starts a comment line.
set -euo pipefail
# shellcheck source=lib.sh
. "$(dirname "$0")/lib.sh"

input=$(cat)
file=$(tool_input file_path <<<"$input") || exit 2
[[ -f $file ]] || exit 0
root=$(project_root "$(dirname "$file")")
relative=${file#"$root"/}

case $relative in *.md) exit 0 ;; esac
gate='(^|/)\.?justfile$|(^|/)\.(github/workflows|azuredevops|circleci)/|(^|/)(azure-pipelines[^/]*\.ya?ml|\.gitlab-ci\.ya?ml|\.pre-commit-config\.ya?ml|prek\.toml|\.?deny\.toml|\.?clippy\.toml|\.?rustfmt\.toml|\.cargo/mutants\.toml|\.claude/settings(\.local)?\.json|\.claude/oracle-paths)$'
tests='(^|/)(tests?|__tests__|spec)/|(^|/)tests\.rs$|_test\.[^/]+$|\.(test|spec)\.[^/]+$|(^|/)(test_[^/]+|conftest)\.py$'
# Whether the project lists $relative in .claude/oracle-paths. It runs inside an `elif`, where
# `set -e` and the ERR trap are off, so every failure is handled here.
listed() {
  local paths=$root/.claude/oracle-paths line n=0 status found=1
  [[ -e $paths ]] || return 1
  [[ -f $paths && -r $paths ]] ||
    die "$paths exists but is not a readable file, so the project's protected paths cannot be read. Make it a file of extended regular expressions, one per line, or remove it"
  while IFS= read -r line || [[ -n $line ]]; do
    n=$((n + 1))
    line=${line%$'\r'}
    # Skipped before matching: an empty pattern is an error, and a blank one matches every path.
    [[ $line =~ ^[[:space:]]*(#|$) ]] && continue
    # Status 2 is an invalid pattern, which bash 3.2 does not report through ERR: read it here.
    set +e
    [[ $relative =~ $line ]]
    status=$?
    set -e
    ((status != 2)) ||
      die "line $n of $paths is not an extended regular expression ($line), so the project's protected paths cannot be checked. Fix or remove that line"
    # No early return: every line is checked on every call, so a bad one is never hidden.
    ((status != 0)) || found=0
  done <"$paths"
  return "$found"
}

shopt -s nocasematch
if [[ $relative =~ $gate ]]; then
  scope='gate'
elif [[ $relative =~ $tests ]] || listed; then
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
  def skips: lines | map(select(test("^#\\[(cfg_attr\\(.*\\b)?ignore|^#!?\\[cfg\\((?!test\\))|\\bpytest\\.(mark\\.)?(skip|xfail)|@unittest\\.skip|\\.skipTest\\(|\\b(it|test|describe)\\.(skip|only|todo)\\b|^(x(it|test|describe)|f(it|describe))\\(|\\bt\\.Skip(f|Now)?\\("))) | length;
  # Whether a line of $before is missing from $after, counting repeats, or $after adds a skip.
  def weakens($before; $after):
    ($after | lines | group_by(.) | map({key: .[0], value: length}) | from_entries) as $kept
    | any($before | lines | group_by(.)[]; length > ($kept[.[0]] // 0))
      or ($after | skips) > ($before | skips);
  def unix: gsub("\r\n"; "\n");
  "#[cfg(test)]" as $marker
  # The part of a whole file that is guarded.
  | def region: unix | if $scope == "inline" then split($marker) as $parts
      | if ($parts | length) > 1 then $marker + ($parts[1:] | join($marker)) else "" end
    else . end;
  .tool_input as $call
  | ($current | region) as $region
  | if $scope == "gate" then true
    elif $call | has("content") then weakens($region; $call.content | region)
    else
      ($call.old_string // "" | unix) as $old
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
