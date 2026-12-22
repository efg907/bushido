#!/usr/bin/env bash
# The behavior of every hook, run against throwaway git repositories. Nothing here reads or writes
# the machine's own configuration: each case gets a temporary HOME and no global git config.
set -uo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
H=$here/plugin/hooks
# shellcheck source=lib.sh
. "$here/tests/lib.sh"

# A git hook (prek's pre-push runs this suite) exports GIT_DIR and friends, which would point every
# git command below at the real repository. Drop every variable git says is repository-local.
# shellcheck disable=SC2046 # one variable name per word
unset $(git rev-parse --local-env-vars)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
export HOME=$T/home GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 GIT_CEILING_DIRECTORIES=$T
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
mkdir -p "$HOME"

# Hooks run under macOS's /bin/bash 3.2 where it exists, so a newer bash feature fails here.
hookbash=/bin/bash
[[ -x $hookbash ]] || hookbash=$(command -v bash)
# PATHs with only what the hooks need, less `just` or `jq`.
nojust=$T/nojust nojq=$T/nojq
mkdir -p "$nojust" "$nojq"
for tool in jq git cat sed tail find mktemp rm cp dirname basename env grep; do ln -s "$(command -v "$tool")" "$nojust/$tool"; done
for tool in just git cat sed tail find mktemp rm cp dirname basename env grep; do ln -s "$(command -v "$tool")" "$nojq/$tool"; done

project() { # project JUSTFILE: a new git repository holding JUSTFILE as its justfile
  local dir
  dir=$(mktemp -d "$T/project.XXXXXX") && git -C "$dir" init -q
  [[ -z $1 ]] || printf '%s\n' "$1" >"$dir/justfile"
  echo "$dir"
}

# hook NAME DIR INPUT: run hook NAME in project DIR; sets CODE, OUT and ERR.
hook() {
  OUT=$(cd "$2" && CLAUDE_PROJECT_DIR=$2 "$hookbash" "$H/$1.sh" <<<"$3" 2>"$T/err")
  CODE=$?
  ERR=$(<"$T/err")
}
expect() { # expect LABEL CODE [TEXT-IN-OUTPUT]
  if [[ $CODE != "$2" ]]; then fail "$1: exit $CODE, wanted $2 (stdout: $OUT) (stderr: $ERR)"
  elif [[ -n ${3:-} && "$OUT$ERR" != *"$3"* ]]; then fail "$1: output lacks '$3' (stdout: $OUT) (stderr: $ERR)"
  else pass "$1"; fi
}
asks() { # asks LABEL: the hook asked
  if [[ $CODE == 0 ]] && jq -e '.hookSpecificOutput.permissionDecision == "ask"' <<<"$OUT" >/dev/null 2>&1
  then pass "$1"; else fail "$1: did not ask (exit $CODE, stdout: $OUT, stderr: $ERR)"; fi
}
allows() { # allows LABEL: the hook exited 0 and said nothing
  if [[ $CODE == 0 && -z $OUT ]]; then pass "$1"; else fail "$1: exit $CODE, stdout: $OUT, stderr: $ERR"; fi
}
edit() { jq -nc --arg f "$1" --arg o "$2" --arg n "$3" '{tool_input: {file_path: $f, old_string: $o, new_string: $n}}'; }
write() { jq -nc --arg f "$1" --arg c "$2" '{tool_input: {file_path: $f, content: $c}}'; }

echo "--- manifests"
if jq -e . "$here/.claude-plugin/marketplace.json" "$here/plugin/.claude-plugin/plugin.json" >/dev/null; then pass "the manifests are JSON"; else fail "a manifest is not JSON"; fi
registered=()
# shellcheck disable=SC2016 # the literal placeholder, as hooks.json holds it
while IFS= read -r line; do registered+=("$line"); done < <(jq -r '.hooks[][].hooks[].command' "$here/plugin/hooks/hooks.json" | sed 's|^"${CLAUDE_PLUGIN_ROOT}"/||')
for script in "${registered[@]}"; do
  if [[ -x $here/plugin/$script ]]; then pass "hooks.json runs $script, which is executable"; else fail "hooks.json names $script, which is not an executable file in plugin/"; fi
done
if (( ${#registered[@]} == 5 )); then pass "all five hooks are registered"; else fail "hooks.json registers ${#registered[@]} hooks, wanted 5"; fi

# Claude Code tolerates frontmatter that is not YAML, such as an unquoted `: ` in a description;
# GitHub does not, and shows an error in place of the metadata.
d=$(project '')
printf 'repos:\n  - repo: builtin\n    hooks:\n      - id: check-yaml\n' >"$d/.pre-commit-config.yaml"
documents=0
while IFS= read -r -d '' document; do
  [[ $(head -n 1 "$here/$document") == --- ]] || continue
  documents=$((documents + 1))
  mkdir -p "$d/$(dirname "$document")"
  sed -n '2,/^---$/{/^---$/!p;}' "$here/$document" >"$d/$document.yaml"
done < <(git -C "$here" ls-files -z '*.md')
git -C "$d" add -A
if (( documents == 0 )); then fail "no Markdown file with frontmatter was found, so none was checked"
elif output=$(cd "$d" && prek run --all-files 2>&1); then pass "the frontmatter of all $documents Markdown files that have it is YAML"
else fail "frontmatter is not YAML; quote the value the error points at: $output"; fi

echo "--- session-start"
d=$(project '')
hook session-start "$d" '{}'
expect "prints the principles" 0 "Correctness > Verifiability"
if (( $(wc -c <"$here/plugin/principles.md") < 10000 )); then pass "principles fit Claude Code's 10,000-character cap"
else fail "plugin/principles.md is over the 10,000 characters a SessionStart hook can inject; shorten it"; fi

echo "--- guard-oracle"
d=$(project '')
mkdir -p "$d/tests" "$d/src" "$d/.github/workflows" "$d/.claude" "$d/dir with space/tests"
printf 'assert one\nassert two\nassert two\n' >"$d/tests/a.sh"
printf 'fn f() {}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { assert!(true); }\n}\n' >"$d/src/lib.rs"
printf '# notes\nold\n' >"$d/tests/README.md"
hook guard-oracle "$d" "$(edit "$d/tests/a.sh" 'assert one' $'assert one\nassert three')"
allows "adding to a test is free"
hook guard-oracle "$d" "$(edit "$d/tests/a.sh" 'assert one' '    assert one')"
allows "reindenting a test is free"
hook guard-oracle "$d" "$(edit "$d/tests/a.sh" 'assert one' 'assert 1')"
asks "changing an assertion asks"
hook guard-oracle "$d" "$(edit "$d/tests/a.sh" 'assert one' '# assert one')"
asks "commenting out an assertion asks"
hook guard-oracle "$d" "$(edit "$d/tests/a.sh" $'assert one\n' '')"
asks "deleting an assertion asks"
for marker in '#[ignore]' '#[cfg(any())]' '#![cfg(any())]' '@pytest.mark.skip' '@pytest.mark.xfail' '@unittest.skip("x")' 'it.skip("x")' 'test.skip("x")' 'describe.skip("x")' 'xit("x")' 't.Skip()' 'it.only("x")' 'describe.only("x")' 'test.only("x")' 'fit("x")' 'fdescribe("x")'; do
  hook guard-oracle "$d" "$(edit "$d/tests/a.sh" 'assert one' "$marker"$'\nassert one')"
  asks "adding $marker asks"
done
hook guard-oracle "$d" "$(edit "$d/tests/a.sh" 'assert missing' '')"
allows "an edit of text the file does not hold is left to Edit to refuse"
hook guard-oracle "$d" "$(write "$d/tests/a.sh" $'assert one\nassert two\nassert two\nassert three\n')"
allows "a Write that keeps every line is free"
hook guard-oracle "$d" "$(write "$d/tests/a.sh" $'assert one\n')"
asks "a Write that drops a line asks"
hook guard-oracle "$d" "$(write "$d/tests/a.sh" $'assert one\nassert two\n')"
asks "a Write that drops one of two identical lines asks"
hook guard-oracle "$d" "$(write "$d/tests/a.sh" $'assert one\r\nassert two\r\nassert two\r\n')"
allows "a Write that only changes line endings is free"
hook guard-oracle "$d" "$(write "$d/tests/a.sh" $'assert one\nassert two\nassert two')"
allows "a Write that only changes blank lines is free"
hook guard-oracle "$d" "$(write "$d/tests/new.sh" 'anything')"
allows "a new file is free"
printf 'assert one\n' >"$d/dir with space/tests/b.sh"
hook guard-oracle "$d" "$(edit "$d/dir with space/tests/b.sh" 'assert one' '')"
asks "a test under a path with spaces is guarded"
hook guard-oracle "$d" "$(edit "$d/src/lib.rs" 'assert!(true)' 'assert!(1 == 1)')"
asks "changing an inline Rust test asks"
hook guard-oracle "$d" "$(edit "$d/src/lib.rs" $'#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { assert!(true); }\n}\n' '')"
asks "deleting the inline test module asks"
hook guard-oracle "$d" "$(edit "$d/src/lib.rs" '#[cfg(test)]' '#[cfg(any())]')"
asks "switching off the inline test module asks"
hook guard-oracle "$d" "$(edit "$d/src/lib.rs" $'fn f() {}\n\n#[cfg(test)]' 'fn f() {}')"
asks "an edit that spans into the inline tests and removes the marker asks"
hook guard-oracle "$d" "$(write "$d/src/lib.rs" $'fn f() {}\n\n#[cfg(any())]\nmod tests {\n    #[test]\n    fn t() { assert!(true); }\n}\n')"
asks "a Write that switches off the inline tests asks"
hook guard-oracle "$d" "$(write "$d/src/lib.rs" $'fn f() {}\n')"
asks "a Write that drops the inline tests asks"
hook guard-oracle "$d" "$(write "$d/src/lib.rs" $'fn f() { g() }\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { assert!(true); }\n}\n')"
allows "a Write that changes only code before #[cfg(test)] is free"
hook guard-oracle "$d" "$(edit "$d/src/lib.rs" 'fn f() {}' 'fn f() { g() }')"
allows "changing Rust code before #[cfg(test)] is free"
printf 'fn g() {}\n' >"$d/src/plain.rs"
hook guard-oracle "$d" "$(edit "$d/src/plain.rs" 'fn g() {}' '')"
allows "a Rust file without tests is free"
hook guard-oracle "$d" "$(edit "$d/tests/README.md" 'old' 'new')"
allows "documentation is free"
for fixture in tests/fixtures/out.txt tests/golden.rst; do
  mkdir -p "$(dirname "$d/$fixture")"; printf 'expected\n' >"$d/$fixture"
  hook guard-oracle "$d" "$(edit "$d/$fixture" 'expected' 'whatever')"
  asks "a fixture is guarded: $fixture"
done
printf 'old\n' >"$d/notes.txt"
hook guard-oracle "$d" "$(edit "$d/notes.txt" 'old' 'new')"
allows "text outside the tests is free"
for gate in justfile Justfile .github/workflows/ci.yml .pre-commit-config.yaml deny.toml clippy.toml rustfmt.toml .cargo/mutants.toml .claude/settings.json .claude/settings.local.json; do
  mkdir -p "$(dirname "$d/$gate")"
  printf 'test:\n    cargo test\n' >"$d/$gate"
  hook guard-oracle "$d" "$(edit "$d/$gate" '    cargo test' $'    cargo test || true')"
  asks "any change to the gate asks: $gate"
done
hook guard-oracle "$d" "$(edit "$d/justfile" '    cargo test' $'    cargo test\n    echo more')"
asks "even adding to the gate asks"
if [[ $OUT == *"Changes the gate (justfile)"* ]]; then pass "the gate's reason names the gate"; else fail "the gate's reason is wrong: $OUT"; fi
hook guard-oracle "$d" "$(edit "$d/tests/a.sh" 'assert one' '')"
if [[ $OUT == *"Weakens the oracle (tests/a.sh)"* ]]; then pass "a test's reason names the test"; else fail "the test's reason is wrong: $OUT"; fi
for test in spec/x.rb test/x.c src/x_test.go web/app.test.ts web/app.spec.ts pkg/test_parse.py tests/conftest.py src/tests.rs __tests__/x.js; do
  mkdir -p "$(dirname "$d/$test")"
  printf 'assert one\n' >"$d/$test"
  hook guard-oracle "$d" "$(edit "$d/$test" 'assert one' '')"
  asks "removing from a test asks: $test"
done
# A project's own protected paths, from .claude/oracle-paths.
d=$(project '')
mkdir -p "$d/.claude" "$d/golden" "$d/pkg/testdata" "$d/src" "$d/docs"
# A comment, a blank line, a line of spaces, a CRLF line, and a last line with no newline.
printf '# notes\n\n  \n^golden/\r\n^src/gen\\.rs$\n^docs/\n^PKG/TestData/' >"$d/.claude/oracle-paths"
for f in golden/out.txt pkg/testdata/a.txt notes.txt "a # notes  b.txt" docs/a.md; do printf 'expected\n' >"$d/$f"; done
printf 'fn g() {}\n' >"$d/src/gen.rs"
hook guard-oracle "$d" "$(edit "$d/golden/out.txt" 'expected' '')"
asks "a listed path is guarded, its CRLF line read"
if [[ $OUT == *"Weakens the oracle (golden/out.txt)"* ]]; then pass "a listed path's reason names it"; else fail "a listed path's reason is wrong: $OUT"; fi
hook guard-oracle "$d" "$(edit "$d/golden/out.txt" 'expected' $'expected\nmore')"
allows "adding to a listed path is free"
hook guard-oracle "$d" "$(edit "$d/notes.txt" 'expected' '')"
allows "a path no line lists is free"
hook guard-oracle "$d" "$(edit "$d/pkg/testdata/a.txt" 'expected' '')"
asks "listed paths match ignoring case, and the last line needs no newline"
hook guard-oracle "$d" "$(edit "$d/a # notes  b.txt" 'expected' '')"
allows "comment, blank and space-only lines are not patterns"
hook guard-oracle "$d" "$(edit "$d/src/gen.rs" 'fn g() {}' '')"
asks "a listed Rust file is guarded whole, not only its tests"
hook guard-oracle "$d" "$(edit "$d/docs/a.md" 'expected' '')"
allows "Markdown stays free even when listed"
hook guard-oracle "$d" "$(edit "$d/.claude/oracle-paths" '^golden/' '^golden/')"
asks "the list itself is a gate file"
if [[ $OUT == *"Changes the gate (.claude/oracle-paths)"* ]]; then pass "the list's reason names it"; else fail "the list's reason is wrong: $OUT"; fi
printf '^golden/\n(\n' >"$d/.claude/oracle-paths"
hook guard-oracle "$d" "$(edit "$d/golden/out.txt" 'expected' '')"
expect "an invalid line is refused, even after a line that matches" 2 "line 2 of"
hook guard-oracle "$d" "$(edit "$d/.claude/oracle-paths" '(' '^pkg/')"
asks "a broken list can still be fixed"
rm "$d/.claude/oracle-paths" && mkdir "$d/.claude/oracle-paths"
hook guard-oracle "$d" "$(edit "$d/notes.txt" 'expected' '')"
expect "a list that is not a file is refused" 2 "not a readable file"
d=$(project '')
hook guard-oracle "$d" 'not json'
expect "input it cannot read is refused, with the reason" 2 "hook input is not the JSON"
if [[ $ERR == *"parse error"* ]]; then pass "the refusal carries jq's reason"; else fail "the refusal hides jq's reason: $ERR"; fi

echo "--- post-edit"
d=$(project $'fix *files:\n    @echo "FIXFAIL {{files}}" >&2; exit 1')
touch "$d/a.txt"
hook post-edit "$d" "$(write "$d/a.txt" hi)"
expect "a failing fix reaches Claude" 2 "FIXFAIL $d/a.txt"
hook post-edit "$d" "$(write "$T/elsewhere.txt" hi)"
allows "a file outside the project is left alone"
d=$(project $'fix *files:\n    @true')
hook post-edit "$d" "$(write "$d/a.txt" hi)"
allows "a passing fix is silent"
d=$(project '')
hook post-edit "$d" "$(write "$d/a.txt" hi)"
allows "a project without a justfile has no contract"
d=$(project $'fix *files:\n    @true')
OUT=$(cd "$d" && PATH=$nojust CLAUDE_PROJECT_DIR=$d "$hookbash" "$H/post-edit.sh" <<<"$(write "$d/a.txt" hi)" 2>"$T/err"); CODE=$?; ERR=$(<"$T/err")
expect "a justfile without just is refused" 2 "\`just\` is not installed"

echo "--- stop-gate"
d=$(project $'check:\n    @echo checked >> runs\n    @if [ -e broken ]; then echo GATEFAIL; exit 1; fi')
echo runs >"$d/.gitignore"
runs() { if [[ -f $d/runs ]]; then wc -l <"$d/runs" | tr -d " "; else echo 0; fi; }
hook stop-gate "$d" '{"stop_hook_active": false}'
allows "a passing gate lets Claude stop"
hook stop-gate "$d" '{"stop_hook_active": false}'
if [[ $(runs) == 1 ]]; then pass "an unchanged green tree skips the gate"; else fail "the gate ran $(runs) times, wanted 1"; fi
git -C "$d" add -A && git -C "$d" commit -qm x
hook stop-gate "$d" '{"stop_hook_active": false}'
if [[ $(runs) == 1 ]]; then pass "committing a green tree skips the gate"; else fail "the gate ran $(runs) times, wanted 1"; fi
touch "$d/broken"
hook stop-gate "$d" '{"stop_hook_active": false}'
expect "a failing gate keeps Claude working, with its output" 2 "GATEFAIL"
echo attempt >"$d/attempt"
hook stop-gate "$d" '{"stop_hook_active": true}'
expect "a change that still fails keeps Claude working" 2 "GATEFAIL"
hook stop-gate "$d" '{"stop_hook_active": true}'
if [[ $CODE == 0 ]] && jq -e '.systemMessage | test("still fails")' <<<"$OUT" >/dev/null 2>&1; then pass "an unchanged red tree lets Claude stop, saying it is still red"
else fail "an unchanged red tree: exit $CODE, stdout: $OUT, stderr: $ERR"; fi
if [[ $(runs) == 3 ]]; then pass "an unchanged red tree is not checked again"; else fail "the gate ran $(runs) times, wanted 3"; fi
rm "$d/broken"
hook stop-gate "$d" '{"stop_hook_active": true}'
allows "fixing the tree lets Claude stop"
d=$(project $'check:\n    @echo checked >> runs\n    @if [ -e broken ]; then exit 1; fi')
echo runs >"$d/.gitignore"
hook stop-gate "$d" '{}'; touch "$d/broken"; hook stop-gate "$d" '{}'; rm "$d/broken"
hook stop-gate "$d" '{"stop_hook_active": true}'
allows "going back to the green tree lets Claude stop"
if [[ $(runs) == 2 ]]; then pass "the green tree is remembered across a failure"; else fail "the gate ran $(runs) times, wanted 2"; fi
d=$(project $'check:\n    @true')
touch "$d/a" && git -C "$d" add a && chmod 000 "$d/.git/index"
hook stop-gate "$d" '{}'
chmod 644 "$d/.git/index"
expect "an unexpected failure still refuses" 2 "unexpected failure"
d=$(project '')
hook stop-gate "$d" '{}'
allows "a project without a justfile has no gate"
hook stop-gate "$d" 'not json'
expect "input it cannot read is refused" 2 "hook input is not the JSON"
d=$(project $'check:\n    @true\n\nbroken recipe here')
hook stop-gate "$d" '{}'
expect "a justfile that does not parse is refused" 2 "does not parse"
d=$(project $'check:\n    @true')
OUT=$(cd "$d" && PATH=$nojust CLAUDE_PROJECT_DIR=$d "$hookbash" "$H/stop-gate.sh" <<<'{}' 2>"$T/err"); CODE=$?; ERR=$(<"$T/err")
expect "a justfile without just is refused" 2 "\`just\` is not installed"
d=$(project $'check:\n    @echo PARENTGATE; exit 1')
mkdir -p "$d/child" && git -C "$d/child" init -q
hook stop-gate "$d/child" '{}'
allows "a justfile in a parent directory is not this project's gate"
d=$(mktemp -d "$T/nogit.XXXX"); printf 'check:\n    @echo checked >> runs\n' >"$d/justfile"
hook stop-gate "$d" '{}'; hook stop-gate "$d" '{}'
if [[ $(wc -l <"$d/runs" | tr -d ' ') == 2 ]]; then pass "outside git the gate runs on every stop"; else fail "outside git the gate ran $(wc -l <"$d/runs") times, wanted 2"; fi

echo "--- post-edit, continued"
d=$(project $'fix *files:\n    @true\n\nbroken recipe here')
hook post-edit "$d" "$(write "$d/a.txt" hi)"
expect "a justfile that does not parse is refused" 2 "does not parse"

hook post-edit "$d" 'not json'
expect "input it cannot read is refused" 2 "hook input is not the JSON"
for name in session-start guard-oracle post-edit stop-gate; do
  OUT=$(cd "$d" && PATH=$nojq CLAUDE_PROJECT_DIR=$d "$hookbash" "$H/$name.sh" <<<'{}' 2>"$T/err"); CODE=$?; ERR=$(<"$T/err")
  expect "$name refuses on a machine without jq" 2 "jq is not installed"
done

echo "--- sessions in a worktree"
# The desktop app leaves CLAUDE_PROJECT_DIR on the main checkout while the session works in a
# worktree, so every hook has to find the worktree from the file or the input's cwd.
d=$(project $'fix *files:\n    @echo "FIX $(git branch --show-current)" >&2; exit 1\n\ncheck:\n    @echo "GATE $(git branch --show-current)"; [ ! -e broken ]')
mkdir -p "$d/.github/workflows" "$d/golden" "$d/.claude" "$d/sub"
echo x >"$d/.github/workflows/ci.yml"; echo expected >"$d/golden/out.txt"; echo '^golden/' >"$d/.claude/oracle-paths"
cp "$d/justfile" "$d/sub/justfile"
git -C "$d" add -A && git -C "$d" commit -qm x
for w in "$d/.claude/worktrees/inside" "$d-worktrees/beside"; do
  branch=$(basename "$w")
  git -C "$d" worktree add -q -b "$branch" "$w"
  hook post-edit "$d" "$(write "$w/golden/new.txt" hi)"
  expect "post-edit fixes a file in its own worktree ($branch)" 2 "FIX $branch"
  hook guard-oracle "$d" "$(edit "$w/.github/workflows/ci.yml" 'x' 'y')"
  asks "a worktree's gate is guarded ($branch)"
  hook guard-oracle "$d" "$(edit "$w/golden/out.txt" 'expected' '')"
  asks "a worktree's listed paths are guarded ($branch)"
  touch "$w/broken"
  hook stop-gate "$d" "$(jq -nc --arg d "$w/golden" '{cwd: $d}')"
  expect "the gate checks the worktree the session is in ($branch)" 2 "GATE $branch"
  touch "$w/sub/broken"
  hook stop-gate "$d/sub" "$(jq -nc --arg d "$w" '{cwd: $d}')"
  expect "a project in a subdirectory keeps its place in the worktree ($branch)" 2 "GATE $branch"
done
hook stop-gate "$d" "$(jq -nc --arg d "$T" '{cwd: $d}')"
allows "a cwd outside the repository leaves the gate on the project"
touch "$d/broken"
hook stop-gate "$d" "$(jq -nc --arg d "$d/.claude/worktrees/gone" '{cwd: $d}')"
expect "a cwd that no longer exists leaves the gate on the project" 2 "GATE"
hook stop-gate "$d" '{"cwd": 1}'
expect "a cwd that is not a string is refused" 2 "cwd"

echo "--- worktree"
# clone: a remote with one commit on main, and a main checkout cloned from it; sets R and M.
clone() {
  R=$(mktemp -d "$T/remote.XXXXXX") M=$(mktemp -d "$T/repo.XXXXXX")
  M=$(cd -P "$M" && pwd) # the hook reports physical paths; macOS's temp directory is a symlink
  git init -q --bare -b main "$R"
  git clone -q "$R" "$M" 2>/dev/null
  git -C "$M" commit -q --allow-empty -m one && git -C "$M" push -q origin main 2>/dev/null
  git -C "$M" remote set-head origin main >/dev/null
}
upstream() { # upstream: a commit on the remote's main that the main checkout has not fetched
  local other=$T/other.$RANDOM
  git clone -q "$R" "$other" 2>/dev/null && git -C "$other" commit -q --allow-empty -m two && git -C "$other" push -q origin main 2>/dev/null
}
clone; upstream
hook worktree "$M" '{"name": "42-thing"}'
tree=$(dirname "$M")/$(basename "$M")-worktrees/42-thing
expect "prints the new worktree's path last" 0
if [[ ${OUT##*$'\n'} == "$tree" && -d $tree ]]; then pass "the worktree sits beside the checkout, named for the task"; else fail "worktree path: got '$OUT', wanted $tree"; fi
if [[ $(git -C "$M" rev-parse main) == $(git -C "$R" rev-parse main) ]]; then pass "the main checkout is fast-forwarded first"; else fail "main was not fast-forwarded"; fi
if [[ $(git -C "$tree" branch --show-current) == 42-thing && $(git -C "$tree" rev-parse HEAD) == $(git -C "$R" rev-parse main) ]]; then pass "the worktree's branch starts at the remote's main"; else fail "the worktree is not on 42-thing at origin/main"; fi
hook worktree "$tree" '{"name": "43-from-inside"}'
expect "a worktree cut from inside another still comes off the main checkout" 0 "$(basename "$M")-worktrees/43-from-inside"
clone; echo x >"$M/dirty"
hook worktree "$M" '{"name": "t"}'
expect "a main checkout with uncommitted changes is refused" 2 "uncommitted changes"
clone; git -C "$M" switch -q -c elsewhere
hook worktree "$M" '{"name": "t"}'
expect "a main checkout off main is refused" 2 "not 'main'"
clone; git -C "$M" commit -q --allow-empty -m local; upstream
hook worktree "$M" '{"name": "t"}'
expect "a main that has diverged from the remote is refused" 2 "cannot be fast-forwarded"
clone
# shellcheck disable=SC2016 # $1 is the recipe's, expanded by just's shell
printf 'set positional-arguments\n\nsetup-worktree main:\n    echo "from $1" > built\n' >"$M/justfile"
git -C "$M" add justfile && git -C "$M" commit -q -m just && git -C "$M" push -q origin main 2>/dev/null
hook worktree "$M" '{"name": "t"}'
if [[ $CODE == 0 && $(cat "${OUT##*$'\n'}/built" 2>/dev/null) == "from $M" ]]; then pass "setup-worktree runs in the new worktree, given the main checkout"; else fail "setup-worktree did not run: exit $CODE, $OUT, $ERR"; fi
if [[ ${OUT##*$'\n'} == "${OUT%%$'\n'*}" ]]; then pass "setup-worktree's output stays off stdout"; else fail "stdout has more than the path: $OUT"; fi
d=$(project ''); git -C "$d" commit -q --allow-empty -m one
hook worktree "$d" '{"name": "t"}'
expect "a repository with no remote cuts from its current branch" 0 "-worktrees/t"
clone
hook worktree "$M" '{"name": "bad..name"}'
expect "an invalid branch name is refused" 2 "not a valid branch name"
hook worktree "$M" '{}'
expect "input without a name is refused" 2 "no worktree name"
hook worktree "$M" 'not json'
expect "input that is not JSON is refused" 2 "no worktree name"
d=$(mktemp -d "$T/plain.XXXXXX")
hook worktree "$d" '{"name": "t"}'
expect "outside git it is refused" 2 "not in a git repository"

echo "--- landing on GitHub"
G=$here/plugin/skills/init/github
for pair in "pr-title.yml:.github/workflows/pr-title.yml" "committed.toml:committed.toml"; do
  if cmp -s "$G/${pair%%:*}" "$here/${pair#*:}"; then pass "this repository's ${pair#*:} is the one init ships"
  else fail "${pair#*:} differs from plugin/skills/init/github/${pair%%:*}; make them the same"; fi
done
fake=$T/fakegh
mkdir -p "$fake"
cat >"$fake/gh" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$GH_LOG"
if [[ $* == *--input* ]]; then cat >>"$GH_LOG"; fi
if [[ $* == "api repos/o/r/rulesets --jq"* ]]; then echo "${GH_RULESET_ID:-}"; fi
EOF
chmod +x "$fake/gh"
protect() { GH_LOG=$T/gh.log PATH=$fake:$PATH "$G/protect.sh" "$@" >/dev/null 2>"$T/err"; }
: >"$T/gh.log"; GH_RULESET_ID=42 protect o/r 'check (ubuntu-latest)' title
log=$(<"$T/gh.log")
if [[ $log == *"--method PUT repos/o/r/rulesets/42"* ]]; then pass "protect.sh updates the ruleset named main"; else fail "protect.sh did not PUT ruleset 42: $log"; fi
if [[ $log == *"allow_rebase_merge=false"* && $log == *"allow_merge_commit=false"* && $log == *"squash_merge_commit_title=PR_TITLE"* ]]; then pass "protect.sh allows squash merges only, titled by the pull request"; else fail "protect.sh merge settings wrong: $log"; fi
body=$(sed -n '/^{/,$p' "$T/gh.log")
if jq -e '[.rules[] | select(.type == "required_status_checks") | .parameters.required_status_checks[] | .context] == ["check (ubuntu-latest)", "title"]' <<<"$body" >/dev/null; then pass "protect.sh requires the named checks"; else fail "protect.sh required checks wrong: $body"; fi
if jq -e '([.rules[].type] | contains(["required_linear_history", "required_signatures", "pull_request", "non_fast_forward"])) and .bypass_actors == [] and (.rules[] | select(.type == "pull_request") | .parameters.allowed_merge_methods) == ["squash"]' <<<"$body" >/dev/null; then pass "the ruleset forbids direct pushes and needs linear, signed history, with no bypass"; else fail "ruleset rules wrong: $body"; fi
: >"$T/gh.log"; GH_RULESET_ID='' protect o/r title
if grep -q -- "--method POST repos/o/r/rulesets" "$T/gh.log"; then pass "protect.sh creates the ruleset when there is none"; else fail "protect.sh did not POST: $(<"$T/gh.log")"; fi
if "$G/protect.sh" o/r >/dev/null 2>&1; then fail "protect.sh ran without a required check"; else pass "protect.sh refuses without a required check"; fi

finish
