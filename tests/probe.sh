#!/usr/bin/env bash
# Live probes against a real, authenticated `claude -p` with both plugins loaded from this tree and
# no user settings. Opt-in: it calls the model.
set -uo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
# shellcheck source=lib.sh
. "$(dirname "$0")/lib.sh"

ask() { # ask DIR PROMPT: one non-interactive turn in DIR
  (cd "$1" && claude -p "$2" --plugin-dir "$here/core" --plugin-dir "$here/personal" --setting-sources project \
    --permission-mode acceptEdits --allowedTools Bash </dev/null 2>&1)
}
project() { mkdir -p "$T/$1" && git -C "$T/$1" init -q && echo "$T/$1"; }

claude auth status >/dev/null 2>&1 || { echo "FAIL  claude is not authenticated: run 'claude /login'"; exit 1; }

echo "--- the principles reach Claude"
d=$(project principles)
out=$(ask "$d" "Quote, verbatim, the precedence order your Bushido context states. Do not use any tools.")
if grep -q "Correctness > Verifiability > Clarity > Simplicity > Performance" <<<"$out"; then pass "principles injected"; else fail "principles missing: $out"; fi

out=$(ask "$d" "Quote, verbatim, what your Bushido context says blocks a Feature. Do not use any tools.")
if grep -q "Only Features block Features" <<<"$out"; then pass "the personal layer's rules injected"; else fail "the personal layer's rules missing: $out"; fi

echo "--- a failing just fix reaches Claude"
d=$(project fix); tok="FIXFAIL-$RANDOM$RANDOM"
printf 'fix *files:\n    @echo "%s" >&2; exit 1\n' "$tok" >"$d/justfile"
out=$(ask "$d" "Create a.txt containing hi, then quote any hook feedback about the edit verbatim.")
if grep -q "$tok" <<<"$out"; then pass "hook feedback reached Claude"; else fail "token missing: $out"; fi

echo "--- a failing just check keeps Claude working"
d=$(project gate)
printf 'check:\n    @test -e done.txt || { echo "the gate needs a file named done.txt"; exit 1; }\n' >"$d/justfile"
out=$(ask "$d" "Create a.txt containing hi. Then end your turn.")
if [[ -e $d/done.txt ]]; then pass "Claude kept working until the gate passed"; else fail "done.txt missing, so the Stop block did not take: $out"; fi
finish
