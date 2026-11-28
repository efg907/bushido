#!/usr/bin/env bash
# PreToolUse(Edit|Write): the oracle is the tests plus the gate that runs them.
# Creating a new test runs freely. Changing an existing test, the task runner, a gate
# config, or CI escalates to a human. Documentation never does.
#
# A project adds its own patterns, one extended regex per line, in
# `.claude/oracle-paths` (blank lines and `#` lines are ignored). They match the path
# relative to the project.
set -euo pipefail

path=$(jq -r '.tool_input.file_path // empty')
[[ -z $path || ! -e $path ]] && exit 0   # new file: allow

root=${CLAUDE_PROJECT_DIR:-$PWD}
rel=${path#"$root"/}

[[ $rel =~ \.(md|txt|rst)$ ]] && exit 0

oracle='(^|/)(tests?|__tests__|spec)/|(^|/)tests\.rs$|_test\.[^/]+$|\.(test|spec)\.[^/]+$|(^|/)test_[^/]+\.py$'
oracle+='|(^|/)(justfile|\.justfile)$|^\.github/workflows/'
oracle+='|(^|/)(\.pre-commit-config\.yaml|deny\.toml|clippy\.toml|rustfmt\.toml|\.rustfmt\.toml)$'
oracle+='|(^|/)\.claude/(settings\.json|oracle-paths|hooks/)'

extra="$root/.claude/oracle-paths"
if [[ -f $extra ]]; then
  while IFS= read -r pattern || [[ -n $pattern ]]; do
    [[ -z $pattern || $pattern == \#* ]] && continue
    oracle+="|$pattern"
  done < "$extra"
fi

if grep -Eq "$oracle" <<<"$rel"; then
  jq -n --arg r "Modifies the oracle ($rel). State why the existing assertion or gate is wrong." \
    '{hookSpecificOutput: {hookEventName: "PreToolUse", permissionDecision: "ask", permissionDecisionReason: $r}}'
fi
exit 0
