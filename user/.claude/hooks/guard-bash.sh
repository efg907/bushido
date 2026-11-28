#!/usr/bin/env bash
# ADR 0002
set -euo pipefail

cmd=$(jq -r '.tool_input.command // empty')
s='[[:space:]]'

deny() { printf 'Blocked: %s\n' "$1" >&2; exit 2; }

strip() {
  local line delim='' out=''
  while IFS= read -r line || [[ -n $line ]]; do
    if [[ -n $delim ]]; then
      [[ ${line//[[:space:]]/} == "$delim" ]] && delim=''
      continue
    fi
    if [[ $line =~ \<\<-?[[:space:]]*[\'\"]?([A-Za-z_][A-Za-z_0-9]*)[\'\"]? ]]; then
      delim=${BASH_REMATCH[1]}
    fi
    out+=$line$'\n'
  done
  sed -E "s/\"[^\"]*\"//g; s/'[^']*'//g" <<<"$out"
}

checked=$(strip <<<"$cmd")

[[ $checked == *--no-verify* ]] \
  && deny "--no-verify skips the gate. Fix the failing hook instead."
[[ $checked =~ push($s.*)?$s(-f|--force)($s|$) ]] \
  && deny "Force push. Use --force-with-lease, and only on your own branch."
[[ $checked =~ reset$s+--hard ]] \
  && deny "git reset --hard discards work. Use git stash or a new branch."
[[ $checked =~ rm$s+-[[:alpha:]]*r[[:alpha:]]*$s+(/|~|\$HOME)/?($s|$) ]] \
  && deny "Recursive delete of / or home."

exit 0
