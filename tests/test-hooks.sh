#!/usr/bin/env bash
# Exercises the hooks against a toy project in a temporary directory. Needs jq, just, git.
set -uo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
H=$here/user/.claude/hooks
P=$(mktemp -d); trap 'rm -rf "$P"' EXIT
mkdir -p "$P/tests" "$P/src/foo" "$P/benches" "$P/.claude"
cd "$P" && git init -q && git config user.email t@t && git config user.name t
export CLAUDE_PROJECT_DIR=$P
FAILED=0; pass() { echo "PASS  $*"; }; fail() { echo "FAIL  $*"; FAILED=1; }

echo "--- guard-bash"
b() { # b EXPECT COMMAND   (EXPECT = allow|block)
  local want=$1 cmd=$2 got
  if jq -n --arg c "$cmd" '{tool_input:{command:$c}}' | "$H/guard-bash.sh" >/dev/null 2>&1; then got=allow; else got=block; fi
  if [[ $got == "$want" ]]; then pass "$want: ${cmd//$'\n'/ ⏎ }"; else fail "wanted $want, got $got: ${cmd//$'\n'/ ⏎ }"; fi
}
b allow 'git push -u origin phase-5'
b allow 'git push --force-with-lease origin phase-5'
b block 'git push origin phase-5 --force'
b block 'git push -f'
b block 'git -C . push -f'
b block 'git commit --no-verify -m x'
b block 'git commit -m x --no-verify'
b allow 'git commit -m "mention --no-verify in prose"'
b allow "git commit -m 'never --no-verify'"
b allow $'git commit -F - <<\'EOF\'\nfeat: x\n\nthe hook rejects --no-verify\nEOF'
b allow 'echo "git push -f is blocked"'
b block 'git reset --hard HEAD~1'
b allow 'git reset --soft HEAD~1'
b block 'rm -rf ~'
b block 'rm -rf /'
b block "rm -rf \$HOME/"
b allow 'rm -rf target'
b allow 'cargo test --all-features'

echo "--- guard-oracle"
touch tests/a.rs src/foo/tests.rs src/lib.rs deny.toml .pre-commit-config.yaml justfile tests/README.md benches/x.rs; mkdir -p .github/workflows; touch .github/workflows/ci.yml
o() { # o EXPECT RELATIVE_PATH
  local want=$1 rel=$2 out got
  out=$(jq -n --arg f "$P/$rel" '{tool_input:{file_path:$f}}' | "$H/guard-oracle.sh")
  [[ -n $out ]] && got=ask || got=allow
  if [[ $got == "$want" ]]; then pass "$want: $rel"; else fail "wanted $want, got $got: $rel"; fi
}
o ask tests/a.rs; o ask src/foo/tests.rs; o ask deny.toml; o ask .pre-commit-config.yaml
o ask justfile; o ask .github/workflows/ci.yml
o allow src/lib.rs; o allow tests/README.md; o allow benches/x.rs; o allow tests/brand-new.rs
printf '# project oracle\n\n(^|/)benches/\n' > .claude/oracle-paths
o ask benches/x.rs
out=$(jq -n --arg f "$P/tests/a.rs" '{tool_input:{file_path:$f}}' | "$H/guard-oracle.sh")
if jq -e '.hookSpecificOutput.permissionDecision == "ask" and .hookSpecificOutput.hookEventName == "PreToolUse"' <<<"$out" >/dev/null; then pass "ask output has the documented shape"; else fail "ask output shape"; fi

echo "--- stop-gate / post-edit"
printf 'check:\n    test ! -e .fail-check\n\nfix +files:\n    test ! -e .fail-fix\n' > justfile
git add -A >/dev/null; git commit -qm init
stop() { printf '{"stop_hook_active": %s}' "${1:-false}" | "$H/stop-gate.sh" >/dev/null 2>"$P/err"; echo $?; }
if [[ $(stop) == 0 ]]; then pass "clean tree: stop allowed without running the gate"; else fail "clean tree"; fi
if touch .fail-check; [[ $(stop) == 2 ]]; then pass "an untracked file counts as a change: the gate runs"; else fail "untracked file should trigger the gate"; fi
echo x > src/lib.rs
if [[ $(stop) == 2 ]]; then pass "dirty tree, gate failing: exit 2"; else fail "failing gate should exit 2"; fi
if grep -q 'just check failed' "$P/err"; then pass "the failure message reaches stderr"; else fail "stderr message"; fi
if [[ $(stop true) == 0 ]]; then pass "stop_hook_active: allowed (no loop)"; else fail "loop guard"; fi
if rm .fail-check; [[ $(stop) == 0 ]]; then pass "dirty tree, gate passing: allowed"; else fail "passing gate"; fi
fix() { printf '{"tool_input":{"file_path":"%s/src/lib.rs"}}' "$P" | "$H/post-edit.sh" >/dev/null 2>"$P/err"; echo $?; }
if [[ $(fix) == 0 ]]; then pass "post-edit: fix passing: 0"; else fail "post-edit pass"; fi
touch .fail-fix
outside=$(mktemp -d)
code=$(printf '{"tool_input":{"file_path":"%s/notes.md"}}' "$outside" | "$H/post-edit.sh" >/dev/null 2>&1; echo $?)
rm -rf "$outside"
if [[ $code == 0 ]]; then pass "post-edit: a file outside the project is left alone even when fix would fail"; else fail "post-edit ran on a file outside the project (exit $code)"; fi
if touch .fail-fix; [[ $(fix) == 2 ]]; then pass "post-edit: fix failing: exit 2"; else fail "post-edit should exit 2"; fi
if grep -q 'just fix .* failed' "$P/err"; then pass "post-edit message names the file"; else fail "post-edit message"; fi
rm .fail-fix; printf 'check:\n    true\n' > justfile
if [[ $(fix) == 0 ]]; then pass "post-edit: no fix recipe: no-op"; else fail "no fix recipe"; fi
if rm justfile; [[ $(stop) == 0 ]]; then pass "no justfile: stop allowed"; else fail "no justfile"; fi

echo "--- reinject"
printf '# inv\n- a fact\n' > .claude/invariants.md
if out=$("$H/reinject.sh"); grep -q 'Correctness > Verifiability' <<<"$out" && grep -q 'a fact' <<<"$out"; then pass "precedence and invariants printed"; else fail "reinject"; fi
exit $FAILED
