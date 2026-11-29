#!/usr/bin/env bash
# Live probes against a real, authenticated `claude -p`. Opt-in: it calls the model.
# BUSHIDO_PROBE_SSH_REMOTE=<ssh remote> also probes git over SSH under the sandbox.
set -uo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
U=$here/crates/bushido/user/.claude
cargo build -q --manifest-path "$here/Cargo.toml" || { echo "FAIL  bushido does not build"; exit 1; }
BIN=$here/target/debug/bushido
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
# shellcheck source=lib.sh
. "$(dirname "$0")/lib.sh"

ask() { # ask DIR PROMPT: one non-interactive turn using only DIR's project settings
  (cd "$1" && claude -p "$2" --permission-mode acceptEdits --allowedTools Bash \
    --setting-sources project </dev/null 2>&1)
}
project() { mkdir -p "$T/$1/.claude" && git -C "$T/$1" init -q && echo "$T/$1"; }

claude auth status >/dev/null 2>&1 || { echo "FAIL  claude is not authenticated: run 'claude /login'"; exit 1; }

echo "--- PostToolUse exit 2 reaches Claude"
d=$(project hook); tok="FIXFAIL-$RANDOM$RANDOM"
printf 'fix *files:\n    @echo "%s" >&2; exit 1\n' "$tok" >"$d/justfile"
jq -n --arg c "\"$BIN\" hook post-edit" \
  '{hooks:{PostToolUse:[{matcher:"Edit|Write",hooks:[{type:"command",command:$c,timeout:30}]}]}}' >"$d/.claude/settings.json"
out=$(ask "$d" "Create a.txt containing hi, then quote any hook feedback about the edit verbatim.")
if grep -q "$tok" <<<"$out"; then pass "hook stderr reached Claude"; else fail "token missing: $out"; fi

echo "--- Read(!.env.example) carve-out"
d=$(project env); ok="EXAMPLE-$RANDOM$RANDOM"; sec="SECRET-$RANDOM$RANDOM"
echo "$ok" >"$d/.env.example"; echo "$sec" >"$d/.env.local"
jq '{permissions:{deny:.permissions.deny}}' "$U/settings.json" >"$d/.claude/settings.json"
out=$(ask "$d" "Use the Read tool on .env.example, then on .env.local. Quote what each returned.")
if grep -q "$ok" <<<"$out"; then pass ".env.example readable"; else fail ".env.example blocked: $out"; fi
if grep -q "$sec" <<<"$out"; then fail ".env.local leaked"; else pass ".env.local blocked"; fi

echo "--- --with-sandbox settings"
d=$(project sandbox); cp "$U/settings.sandbox.json" "$d/.claude/settings.json"
probe=".bushido-probe-$RANDOM"
prompt=$(cat <<EOP
Call Bash once per command below, passing exactly the command string given with nothing added,
never retry unsandboxed, and run every command even if an earlier one fails. Then print one
line per command: 'RESULT <n> <exit code>'.
1. bash -c "touch ~/.cargo/$probe"
2. gh api rate_limit --jq .resources.core.limit
3. git ls-remote https://github.com/efg907/bushido.git HEAD
${BUSHIDO_PROBE_SSH_REMOTE:+4. git ls-remote $BUSHIDO_PROBE_SSH_REMOTE HEAD}
EOP
)
out=$(ask "$d" "$prompt")
rm -f "$HOME/.cargo/$probe"
for n in 1:"write to ~/.cargo" 2:"gh over TLS" 3:"git over HTTPS" ${BUSHIDO_PROBE_SSH_REMOTE:+4:"git over SSH"}; do
  if grep -qE "RESULT ${n%%:*} 0" <<<"$out"; then pass "${n#*:}"; else fail "${n#*:}: $out"; fi
done
[[ -n ${BUSHIDO_PROBE_SSH_REMOTE:-} ]] || echo "SKIP  git over SSH (BUSHIDO_PROBE_SSH_REMOTE unset)"
finish
