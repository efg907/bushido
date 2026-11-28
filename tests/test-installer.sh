#!/usr/bin/env bash
# Exercises install.sh against a throwaway HOME. Needs jq, just, git.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
# shellcheck source=lib.sh
. "$ROOT/tests/lib.sh"
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
mkdir -p "$T/home/.claude" "$T/proj"
export HOME="$T/home"                       # everything below sees only this HOME
[[ $HOME == "$T/home" ]] || { echo "HOME guard failed"; exit 1; }
git -C "$T/proj" init -q
cat > "$HOME/.claude/settings.json" <<'JSON'
{
  "autoMode": {
    "allow": ["$defaults", "Bash(prek run --all-files:*)"],
    "environment": ["### Org-wide", "**Host containment**: None configured", "**Organization**: None configured"]
  },
  "agentPushNotifEnabled": true,
  "hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "/usr/local/bin/mine.sh"}]}]}
}
JSON
clean() { sed 's/\x1b\[[0-9;]*m//g' | sed "s#$T#\$T#g"; }
echo "--- 1 dry run writes nothing"
before=$(find "$HOME" "$T/proj" -type f -not -path '*/.git/*' | sort | xargs shasum | shasum)
"$ROOT/install.sh" --dry-run "$T/proj" >/dev/null
after=$(find "$HOME" "$T/proj" -type f -not -path '*/.git/*' | sort | xargs shasum | shasum)
if [[ $before == "$after" ]]; then pass "dry run changed nothing"; else fail "dry run changed files"; fi

echo "--- 2 real install"
"$ROOT/install.sh" "$T/proj" 2>&1 | clean | sed 's/^/    /'
s="$HOME/.claude/settings.json"
if jq -e '.autoMode.allow | index("$defaults") != null' "$s" >/dev/null; then pass "existing autoMode.allow kept"; else fail "autoMode lost"; fi
if jq -e '.agentPushNotifEnabled == true' "$s" >/dev/null; then pass "other existing keys kept"; else fail "keys lost"; fi
if jq -e '.sandbox == null' "$s" >/dev/null; then pass "no sandbox by default"; else fail "sandbox present"; fi
if jq -e '(.autoMode.environment | map(select(startswith("**Host containment**"))) | .[0]) | startswith("**Host containment**: None configured")' "$s" >/dev/null; then pass "containment line left alone"; else fail "containment line changed"; fi
if jq -e '.permissions | has("allow") | not' "$s" >/dev/null; then pass "no global allow list"; else fail "global allow present"; fi
# ADR 0009
if jq -e '[.hooks[][].hooks[] | select(.command | test("\\.claude/hooks/")) | .timeout] | all(. != null)' "$s" >/dev/null; then pass "every bushido hook has a timeout"; else fail "bushido hook without timeout"; fi
if n=$(jq '[.hooks[][].hooks[] | select(.command | test("\\.claude/hooks/"))] | length' "$s"); [[ $n == 5 ]]; then pass "5 bushido hooks registered"; else fail "expected 5 bushido hooks, got $n"; fi

for f in skills/adr/SKILL.md skills/test/SKILL.md skills/test/references/rust.md rules/bushido.md agents/reviewer.md; do
  if [[ -f $HOME/.claude/$f ]]; then pass "installed ~/.claude/$f"; else fail "missing ~/.claude/$f"; fi
done

echo "--- 3 second run is a no-op"
nb1=$(find "$HOME/.claude/backups" -mindepth 1 -maxdepth 1 2>/dev/null | wc -l | tr -d ' ')
h1=$(find "$HOME/.claude" -type f -not -path '*/backups/*' | sort | xargs shasum | shasum)
"$ROOT/install.sh" "$T/proj" >/dev/null 2>&1
h2=$(find "$HOME/.claude" -type f -not -path '*/backups/*' | sort | xargs shasum | shasum)
nb2=$(find "$HOME/.claude/backups" -mindepth 1 -maxdepth 1 2>/dev/null | wc -l | tr -d ' ')
if [[ $h1 == "$h2" ]]; then pass "files unchanged on re-run"; else fail "re-run changed files"; fi
if [[ $nb1 == "$nb2" ]]; then pass "no new backup directory ($nb1 -> $nb2)"; else fail "re-run made a backup ($nb1 -> $nb2)"; fi

echo "--- 4 project layer"
for f in AGENTS.md CLAUDE.md justfile .claude/settings.json .claude/rules/tests.md .claude/invariants.md .claude/oracle-paths.example docs/adr/.gitkeep; do
  if [[ -e $T/proj/$f ]]; then pass "added $f"; else fail "missing $f"; fi
done
if grep -qx 'CLAUDE.local.md' "$T/proj/.gitignore"; then pass ".gitignore updated"; else fail ".gitignore"; fi
# ADR 0008
if jq -e '.permissions.allow | index("Bash(just *)") != null' "$T/proj/.claude/settings.json" >/dev/null; then pass "just allow is project-scoped"; else fail "just allow missing from project"; fi

echo "--- 5 re-install replaces bushido's hooks and keeps the user's own"
if jq -e '[.hooks[][].hooks[].command] | index("/usr/local/bin/mine.sh") != null' "$HOME/.claude/settings.json" >/dev/null; then pass "user's own hook kept"; else fail "user hook lost"; fi
if jq -e '[.hooks[][].hooks[].command] | map(select(test("guard-bash"))) | length == 1' "$HOME/.claude/settings.json" >/dev/null; then pass "guard-bash registered once"; else fail "guard-bash duplicated"; fi

echo "--- 6 --with-sandbox"
export HOME="$T/home"
"$ROOT/install.sh" --with-sandbox >/dev/null 2>&1
s="$HOME/.claude/settings.json"
if jq -e '.sandbox.enabled == true and (.sandbox.network.allowedDomains | index("api.github.com") != null)' "$s" >/dev/null; then pass "sandbox enabled, api.github.com allowed"; else fail "sandbox merge"; fi
if jq -e '(.sandbox.filesystem.allowWrite | index("~/.cargo") != null) and (.sandbox.excludedCommands | index("gh *") != null)' "$s" >/dev/null; then pass "cargo writes and gh exclusion merged"; else fail "sandbox allowWrite/excludedCommands merge"; fi
if jq -e '(.autoMode.environment | map(select(startswith("**Host containment**"))) | .[0]) | contains("sandbox enabled")' "$s" >/dev/null; then pass "containment line updated only with the flag"; else fail "containment not updated"; fi
exit $FAILED
