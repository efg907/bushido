#!/usr/bin/env bash
# Bushido installer. Idempotent: safe to re-run, and a re-run that changes nothing writes nothing.
#   ./install.sh [--dry-run] [--with-sandbox] [PROJECT_DIR]
#
#   (no args)        user layer only (~/.claude)
#   PROJECT_DIR      user layer + project layer
#   --dry-run        print what would change, write nothing
#   --with-sandbox   also enable Claude Code's Bash sandbox (settings.sandbox.json) and tell
#                    auto mode so. Opt-in because it has not been tested against every
#                    toolchain: try it in a throwaway project first.
#
# Never overwrites a file you wrote: a changed file is backed up first, and existing project
# instruction files are left alone and reported.
set -euo pipefail

src=$(cd "$(dirname "$0")" && pwd)
dst="$HOME/.claude"
ts=$(date +%Y%m%d-%H%M%S)
bak="$dst/backups/bushido-$ts"
version=$(cat "$src/VERSION" 2>/dev/null || echo "?")
dry=0 sandbox=0 proj=''

say()  { printf '\033[1m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[33m !\033[0m %s\n' "$*"; }
die()  { printf '\033[31m x\033[0m %s\n' "$*" >&2; exit 1; }

for arg in "$@"; do
  case $arg in
    --dry-run)      dry=1 ;;
    --with-sandbox) sandbox=1 ;;
    -h|--help)      sed -n '2,15p' "$0"; exit 0 ;;
    -*)             die "unknown option $arg" ;;
    *)              [[ -z $proj ]] || die "one project directory at most"; proj=$arg ;;
  esac
done

# --- preflight -------------------------------------------------------------
for t in jq just git; do command -v "$t" >/dev/null || die "missing $t (brew install $t)"; done
command -v prek >/dev/null || warn "prek not found; the project justfile depends on it"
[[ -z $proj || -d $proj ]] || die "$proj is not a directory"

(( dry )) && say "Bushido $version: dry run, nothing will be written"

backup() { # backup FILE: copy a file that is about to change into the backup directory
  local f=$1
  [[ -e $f ]] || return 0
  mkdir -p "$bak/$(dirname "${f#"$dst"/}")"
  cp -p "$f" "$bak/${f#"$dst"/}"
}

# Copy src -> dest; back up dest first if it exists and differs.
install_file() {
  local from=$1 to=$2 mode=${3:-644}
  if [[ -e $to ]] && cmp -s "$from" "$to"; then return; fi
  if (( dry )); then echo "    would write $to"; return; fi
  backup "$to"
  mkdir -p "$(dirname "$to")"
  install -m "$mode" "$from" "$to"
  echo "    $to"
}

# --- user layer ------------------------------------------------------------
say "User layer -> $dst"
install_file "$src/user/.claude/rules/bushido.md"     "$dst/rules/bushido.md"
install_file "$src/user/.claude/agents/reviewer.md"   "$dst/agents/reviewer.md"
while IFS= read -r f; do
  install_file "$src/user/.claude/${f#"$src"/user/.claude/}" "$dst/${f#"$src"/user/.claude/}"
done < <(find "$src/user/.claude/skills" -type f | sort)
for h in "$src"/user/.claude/hooks/*.sh; do install_file "$h" "$dst/hooks/$(basename "$h")" 755; done

if [[ -e $dst/CLAUDE.md ]] && ! cmp -s "$src/user/.claude/CLAUDE.md" "$dst/CLAUDE.md"; then
  warn "kept your $dst/CLAUDE.md; reconcile with $src/user/.claude/CLAUDE.md during the audit"
elif [[ ! -e $dst/CLAUDE.md ]]; then
  install_file "$src/user/.claude/CLAUDE.md" "$dst/CLAUDE.md"
fi

# Merge settings: your keys win; list fields are unioned in order (order matters for
# gitignore-style negations such as Read(!.env.example)); the hook groups bushido owns are
# replaced by this version's, and yours are kept.
say "Merging settings.json"
cur="$dst/settings.json"
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
if [[ -e $cur ]]; then cp "$cur" "$tmp.cur"; else echo '{}' > "$tmp.cur"; fi
jq -s '
  def union(a; b): reduce ((a // []) + (b // []))[] as $x ([]; if any(.[]; . == $x) then . else . + [$x] end);
  def ours: [.hooks[]?.command] | any(test("\\.claude/hooks/(guard-bash|guard-oracle|post-edit|stop-gate|reinject)\\.sh"));
  .[0] as $c | .[1] as $b
  | ($b * $c)
  | .permissions.allow = union($c.permissions.allow; $b.permissions.allow)
  | .permissions.ask   = union($c.permissions.ask;   $b.permissions.ask)
  | .permissions.deny  = union($c.permissions.deny;  $b.permissions.deny)
  | if (.permissions.allow | length) == 0 then del(.permissions.allow) else . end
  | .hooks = reduce ($b.hooks | keys[]) as $e (($c.hooks // {});
      .[$e] = ((.[$e] // []) | map(select(ours | not))) + $b.hooks[$e])
' "$tmp.cur" "$src/user/.claude/settings.json" > "$tmp"

if (( sandbox )); then
  jq -s '
    def union(a; b): reduce ((a // []) + (b // []))[] as $x ([]; if any(.[]; . == $x) then . else . + [$x] end);
    .[0] as $c | .[1] as $b
    | $c
    | .sandbox.enabled = true
    | .sandbox.network.allowedDomains = union($c.sandbox.network.allowedDomains; $b.sandbox.network.allowedDomains)
    | if .autoMode.environment then
        .autoMode.environment |= map(
          if startswith("**Host containment**")
          then "**Host containment**: Claude Code Bash sandbox enabled (OS-enforced filesystem and network limits). Hooks, file tools, and MCP servers run outside the sandbox on an ordinary developer machine"
          else . end)
      else . end
  ' "$tmp" "$src/user/.claude/settings.sandbox.json" > "$tmp.2" || die "could not merge the sandbox settings"
  mv "$tmp.2" "$tmp"
fi
jq empty "$tmp"

if cmp -s "$tmp" "$cur" 2>/dev/null; then
  echo "    $cur (unchanged)"
elif (( dry )); then
  echo "    would change $cur:"
  diff -u "$tmp.cur" "$tmp" | sed 's/^/      /' || true
else
  backup "$cur"
  mkdir -p "$dst"
  cp "$tmp" "$cur"
  echo "    $cur (backup: $bak/settings.json)"
fi
rm -f "$tmp.cur"

# chezmoi: re-add if ~/.claude is already managed.
if (( ! dry )); then
  if command -v chezmoi >/dev/null && chezmoi managed --include=files 2>/dev/null | grep -q '^\.claude/'; then
    say "chezmoi: adding bushido files to source state"
    chezmoi add "$dst/settings.json" "$dst/rules/bushido.md" "$dst/agents/reviewer.md" \
                "$dst/skills" "$dst"/hooks/*.sh
    [[ -e $dst/CLAUDE.md ]] && chezmoi add "$dst/CLAUDE.md"
    warn "review with: chezmoi git -- status && chezmoi git -- diff"
  else
    warn "$dst is not chezmoi-managed; to manage it: chezmoi add $dst/{settings.json,CLAUDE.md,rules,hooks,agents,skills}"
  fi
fi

# --- project layer ---------------------------------------------------------
if [[ -n $proj ]]; then
  proj=$(cd "$proj" && pwd)
  say "Project layer -> $proj"
  skipped=()
  for f in AGENTS.md CLAUDE.md justfile .claude/settings.json .claude/rules/tests.md \
           .claude/invariants.md .claude/oracle-paths.example; do
    if [[ -e $proj/$f ]]; then skipped+=("$f")
    elif (( dry )); then echo "    would add $f"
    else mkdir -p "$(dirname "$proj/$f")"; cp "$src/project/$f" "$proj/$f"; echo "    $f"; fi
  done
  # An ADR directory that already holds records needs no placeholder.
  if [[ ! -d $proj/docs/adr ]] || [[ -z $(ls -A "$proj/docs/adr") ]]; then
    if (( dry )); then echo "    would add docs/adr/.gitkeep"
    else mkdir -p "$proj/docs/adr"; : > "$proj/docs/adr/.gitkeep"; echo "    docs/adr/.gitkeep"; fi
  fi
  for line in CLAUDE.local.md .claude/settings.local.json; do
    grep -qxF "$line" "$proj/.gitignore" 2>/dev/null && continue
    if (( dry )); then echo "    would add $line to .gitignore"; else echo "$line" >> "$proj/.gitignore"; fi
  done
  ((${#skipped[@]})) && warn "kept existing: ${skipped[*]} (reconcile during the audit)"
  for f in AGENTS.md .claude/invariants.md; do
    [[ -e $proj/$f ]] && grep -qE '<(Project|One sentence|e\.g\.|core|adapters|Facts|Only what|Non-obvious|The three)' "$proj/$f" \
      && warn "$f still has template placeholders; fill them in"
  done
fi

(( dry )) && { say "Dry run done. Nothing was written."; exit 0; }

# --- verify ----------------------------------------------------------------
say "Verifying"
for h in "$dst"/hooks/{guard-bash,guard-oracle,post-edit,stop-gate,reinject}.sh; do bash -n "$h"; done
bash_probe() { jq -n --arg c "$1" '{tool_input:{command:$c}}' | "$dst/hooks/guard-bash.sh" >/dev/null 2>&1; }
bash_probe 'git push --force' && die "guard-bash failed to block a force push"
bash_probe 'git commit --no-verify -m x' && die "guard-bash failed to block --no-verify"
bash_probe 'ls' || die "guard-bash blocked ls"
bash_probe 'git commit -m "never use --no-verify"' || die "guard-bash blocked a commit message that only mentions --no-verify"
jq -e '[.hooks[][].hooks[] | select(.command | test("\\.claude/hooks/")) | .timeout] | all(. != null)' "$cur" >/dev/null \
  || warn "a bushido hook in $cur has no explicit timeout"
if [[ -n $proj ]]; then (cd "$proj" && just --summary | tr ' ' '\n' | grep -qx check) || die "no 'check' recipe in $proj"; fi
say "Done (bushido $version). Next: in Claude Code, run /hooks to confirm registration, then /doctor prompt-audit in each project."
