#!/usr/bin/env bash
# ADR 0003
set -euo pipefail

path=$(jq -r '.tool_input.file_path // empty')
[[ -z $path || ! -e $path ]] && exit 0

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
