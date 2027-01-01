#!/usr/bin/env bash
# The behavior of every hook, run against throwaway git repositories. Nothing here reads or writes
# the machine's own configuration: each case gets a temporary HOME and no global git config.
set -uo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
H=$here/core/hooks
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
# PATHs with only what the hooks need, less `just`, `jq` or `python3`.
nojust=$T/nojust nojq=$T/nojq nopython=$T/nopython
mkdir -p "$nojust" "$nojq" "$nopython"
for tool in jq git cat sed tail find mktemp rm cp dirname basename env grep; do ln -s "$(command -v "$tool")" "$nojust/$tool"; done
for tool in just git cat sed tail find mktemp rm cp dirname basename env grep; do ln -s "$(command -v "$tool")" "$nojq/$tool"; done
for tool in jq just git cat sed tail find mktemp rm cp dirname basename env grep; do ln -s "$(command -v "$tool")" "$nopython/$tool"; done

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
if jq -e . "$here/.claude-plugin/marketplace.json" "$here"/*/.claude-plugin/plugin.json >/dev/null; then pass "the manifests are JSON"; else fail "a manifest is not JSON"; fi
if [[ $(jq -r '.plugins[] | "\(.name) \(.source)"' "$here/.claude-plugin/marketplace.json") == $'bushido-core ./core\nbushido ./personal' &&
  $(jq -r .name "$here/core/.claude-plugin/plugin.json") == bushido-core && $(jq -r .name "$here/personal/.claude-plugin/plugin.json") == bushido ]]; then pass "the marketplace offers the core and the layer under their own names"; else fail "a plugin's name or folder differs between the marketplace and its manifest"; fi
if jq -e '.dependencies == ["bushido-core"]' "$here/personal/.claude-plugin/plugin.json" >/dev/null; then pass "the layer brings the core with it"; else fail "the personal layer does not depend on bushido-core"; fi
if jq -e '.dependencies == null' "$here/core/.claude-plugin/plugin.json" >/dev/null; then pass "the core depends on no layer"; else fail "the core declares a dependency"; fi
registered=()
# shellcheck disable=SC2016 # the literal placeholder, as hooks.json holds it
while IFS= read -r line; do registered+=("$line"); done < <(jq -r '.hooks[][].hooks[].command' "$here/core/hooks/hooks.json" | sed 's|^"${CLAUDE_PLUGIN_ROOT}"/||')
for script in "${registered[@]}"; do
  if [[ -x $here/core/$script ]]; then pass "hooks.json runs $script, which is executable"; else fail "hooks.json names $script, which is not an executable file in core/"; fi
done
if (( ${#registered[@]} == 4 )); then pass "all four hooks are registered"; else fail "hooks.json registers ${#registered[@]} hooks, wanted 4"; fi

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
# shellcheck disable=SC2016 # the literal placeholder, as hooks.json holds it
layer=$(jq -r '.hooks.SessionStart[].hooks[].command' "$here/personal/hooks/hooks.json")
OUT=$(CLAUDE_PLUGIN_ROOT=$here/personal "$hookbash" -c "$layer" 2>"$T/err"); CODE=$? ERR=$(<"$T/err")
expect "the personal layer prints its own rules" 0 "Only Features block Features"
for rules in core/rules.md personal/rules.md; do
  if (( $(wc -c <"$here/$rules") < 10000 )); then pass "$rules fits Claude Code's 10,000-character cap"
  else fail "$rules is over the 10,000 characters a SessionStart hook can inject; shorten it"; fi
done

echo "--- the core stands alone"
# URLs and file paths may name a host; the instructions may not name a tracker, a host or a way to merge.
named=$(cd "$here" && git ls-files -z --cached --others --exclude-standard 'core/*.md' | xargs -0 grep -nHiE '\bgh\b|github|gitlab|azure|jira|\bissues?\b|pull request|squash|/bushido:' | sed -E 's#https?://[^ )`]*##g' | grep -iE '\bgh\b|github|gitlab|azure|jira|\bissues?\b|pull request|squash|/bushido:')
if [[ -z $named ]]; then pass "the core names no tracker, host or way to merge"; else fail "the core names one; say it in general terms, or move it to a layer: $named"; fi
typed=''
for f in "$here"/core/skills/*/SKILL.md; do
  front=$(awk '/^---$/ { if (n++) exit; next } n' "$f")
  grep -qx 'user-invocable: false' <<<"$front" && ! grep -q '^disable-model-invocation: true' <<<"$front" || typed+=" ${f#"$here"/}"
done
if [[ -z $typed ]]; then pass "every core skill is Claude's to follow, not the owner's to type"; else fail "core skills need 'user-invocable: false' and no 'disable-model-invocation', so that only a layer's skills are typed:$typed"; fi
if named=$(grep -n '/bushido-core:' "$here/README.md" "$here/personal/skills/bushido/SKILL.md"); then fail "the owner is told to type a core skill; name the layer's: $named"; else pass "the owner is never told to type a core skill"; fi
missing=''
while IFS= read -r skill; do
  case $skill in
    /bushido-core:*) [[ -f $here/core/skills/${skill#*:}/SKILL.md ]] || missing+=" $skill" ;;
    *) [[ -f $here/personal/skills/${skill#*:}/SKILL.md ]] || missing+=" $skill" ;;
  esac
done < <(cd "$here" && git ls-files -z --cached --others --exclude-standard '*.md' | xargs -0 grep -ohE '/bushido(-core)?:[a-z]+' | sort -u)
if [[ -z $missing ]]; then pass "every skill a document names exists"; else fail "documents name skills that do not exist:$missing"; fi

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
for marker in '#[ignore]' '#[cfg(any())]' '#![cfg(any())]' '@pytest.mark.skip' '@pytest.mark.xfail' '@unittest.skip("x")' 'it.skip("x")' 'test.skip("x")' 'describe.skip("x")' 'xit("x")' 't.Skip()' 'it.only("x")' 'describe.only("x")' 'test.only("x")' 'fit("x")' 'fdescribe("x")' 't.Skipf("x")' 't.SkipNow()' 'pytest.skip("x")' 'pytestmark = pytest.mark.skip' 'it.skip.each([1])("x")' 'xtest("x")' 'test.todo("x")' 'self.skipTest("x")' '#[cfg_attr(unix, ignore)]'; do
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
printf '#[cfg(unix)]\nfn f() {}\n' >"$d/src/unix.rs"
hook guard-oracle "$d" "$(write "$d/src/unix.rs" $'#[cfg(unix)]\nfn f() { g() }\n')"
allows "a Write to Rust code without tests is free, whatever its attributes"
printf 'assert!(x);\n#[cfg(test)]\nassert!(x);\n' >"$d/src/twice.rs"
hook guard-oracle "$d" "$(write "$d/src/twice.rs" $'assert!(x);\n#[cfg(test)]\n')"
asks "an inline assertion is not kept by the same line above the tests"
printf 'assert one\r\nassert two\r\n' >"$d/tests/crlf.sh"
hook guard-oracle "$d" "$(edit "$d/tests/crlf.sh" $'assert one\nassert two' 'pass')"
asks "an edit of several lines in a CRLF test is guarded"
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
for gate in justfile Justfile .github/workflows/ci.yml .azuredevops/build.yml .circleci/config.yml .gitlab-ci.yml azure-pipelines.yml services/azure-pipelines-api.yaml .pre-commit-config.yaml .pre-commit-config.yml prek.toml sub/.github/workflows/ci.yml deny.toml .deny.toml clippy.toml rustfmt.toml .cargo/mutants.toml .claude/settings.json .claude/settings.local.json; do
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
printf '^golden/[[:digit:]]\n' >"$d/.claude/oracle-paths"
hook guard-oracle "$d" "$(edit "$d/notes.txt" 'expected' '')"
expect "a POSIX class, which Python would read as something else, is refused" 2 "line 1 of"
rm "$d/.claude/oracle-paths" && mkdir "$d/.claude/oracle-paths"
hook guard-oracle "$d" "$(edit "$d/notes.txt" 'expected' '')"
expect "a list that is not a file is refused" 2 "not a readable file"
d=$(project '')
hook guard-oracle "$d" 'not json'
expect "input it cannot read is refused, with the reason" 2 "hook input is not the JSON"
if [[ $ERR == *"parse error"* ]]; then pass "the refusal carries jq's reason"; else fail "the refusal hides jq's reason: $ERR"; fi
mkdir "$d/tests" && printf 'assert one\n' >"$d/tests/a.sh"
guard_without() { # guard_without PATH: an edit that weakens a test, with only the tools on PATH
  OUT=$(cd "$d" && PATH=$1 CLAUDE_PROJECT_DIR=$d "$hookbash" "$H/guard-oracle.sh" <<<"$(edit "$d/tests/a.sh" 'assert one' '')" 2>"$T/err")
  CODE=$? ERR=$(<"$T/err")
}
guard_without "$nopython"
expect "a machine without Python is refused" 2 "python3 is not installed"
printf '#!/bin/sh\ncase "$*" in --version) echo Python 3.9.6 ;; *) echo SyntaxError >&2; exit 1 ;; esac\n' >"$nopython/python3" && chmod +x "$nopython/python3"
guard_without "$nopython"
expect "a Python that cannot run the guard is refused, not taken for a yes" 2 "under Python 3.9.6"

echo "--- post-edit"
d=$(project $'fix *files:\n    @echo "FIXFAIL {{files}}" >&2; exit 1')
touch "$d/a.txt"
hook post-edit "$d" "$(write "$d/a.txt" hi)"
expect "a failing fix reaches Claude" 2 "FIXFAIL $d/a.txt"
if [[ $ERR == *"unexpected failure"* ]]; then fail "a failing fix is announced as a hook crash: $ERR"; else pass "a failing fix is not announced as a hook crash"; fi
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
if [[ $ERR == *"unexpected failure"* ]]; then fail "a failing gate is announced as a hook crash: $ERR"; else pass "a failing gate is not announced as a hook crash"; fi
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
d=$(project $'check:\n    @echo checked >> runs\n    @echo GATEFAIL; exit 1')
echo runs >"$d/.gitignore"
git -C "$d" add -A && git -C "$d" commit -qm x
git -C "$d" update-ref refs/remotes/origin/trunk HEAD
hook stop-gate "$d" '{}'
expect "without a known default branch the gate runs" 2 "GATEFAIL"
rm "$d/.git/bushido-gate"
git -C "$d" symbolic-ref refs/remotes/origin/HEAD refs/remotes/origin/trunk
hook stop-gate "$d" '{}'
allows "a clean checkout of origin's default branch skips the gate"
git -C "$d" update-ref refs/remotes/origin/trunk "$(git -C "$d" commit-tree -p HEAD -m later "$(git -C "$d" mktree </dev/null)")"
hook stop-gate "$d" '{}'
allows "a clean checkout behind origin's default branch skips the gate"
if [[ $(runs) == 1 ]]; then pass "what the default branch holds is not checked"; else fail "the gate ran $(runs) times, wanted 1"; fi
touch "$d/new"
hook stop-gate "$d" '{}'
expect "a change on top of the default branch is checked" 2 "GATEFAIL"
git -C "$d" add -A && git -C "$d" commit -qm y && rm "$d/.git/bushido-gate"
hook stop-gate "$d" '{}'
expect "a commit the default branch lacks is checked" 2 "GATEFAIL"
d=$(project $'check:\n    @true')
mkdir "$d/sub" && printf 'check:\n    @echo SUBFAIL; exit 1\n' >"$d/sub/justfile"
hook stop-gate "$d" '{}'
allows "the project at the root passes"
hook stop-gate "$d/sub" '{}'
expect "a project below it is checked on its own" 2 "SUBFAIL"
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

echo "--- landing on GitHub"
G=$here/personal/skills/init/github
for pair in "pr-title.yml:.github/workflows/pr-title.yml" "committed.toml:committed.toml"; do
  if cmp -s "$G/${pair%%:*}" "$here/${pair#*:}"; then pass "this repository's ${pair#*:} is the one init ships"
  else fail "${pair#*:} differs from personal/skills/init/github/${pair%%:*}; make them the same"; fi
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

echo "--- fast-forwarding the main checkout"
up=$T/sync-up; co=$T/sync-co
git init -q -b main "$up" && git -C "$up" commit -q --allow-empty -m one
git clone -q "$up" "$co" && git -C "$co" worktree add -q -b topic "$T/sync-tree"
sync() { OUT=$(cd "$1" && "$hookbash" "$here/personal/skills/build/sync.sh" 2>"$T/err"); CODE=$? ERR=$(<"$T/err"); }
at_origin() { [[ $(git -C "$co" rev-parse HEAD) == $(git -C "$up" rev-parse main) ]]; }
upstream() { echo "$1" >"$up/f" && git -C "$up" add f && git -C "$up" commit -q -m "$1"; }
upstream two; sync "$co"
expect "a stale checkout is fast-forwarded" 0
if at_origin; then pass "it reaches origin's default branch"; else fail "the checkout is still behind"; fi
upstream three; topic=$(git -C "$T/sync-tree" rev-parse HEAD); sync "$T/sync-tree"
expect "it works from a worktree" 0
if at_origin && [[ $(git -C "$T/sync-tree" rev-parse HEAD) == "$topic" ]]; then pass "the main checkout moves and the worktree does not"; else fail "wrong checkout moved"; fi
upstream four; echo mine >"$co/f"; sync "$co"
expect "changes in the way are refused" 1 "cannot be fast-forwarded"
if [[ $(<"$co/f") == mine ]] && ! at_origin; then pass "the changes are kept"; else fail "the refused checkout changed"; fi
git -C "$co" checkout -q f; git -C "$co" switch -q -c other; sync "$co"
expect "a checkout on another branch is left alone" 1 "is on 'other', not 'main'"
if at_origin; then fail "another branch was moved"; else pass "the other branch does not move"; fi
git -C "$co" switch -q main; git -C "$co" commit -q --allow-empty -m local; sync "$co"
expect "a checkout with commits of its own is refused" 1 "commits of its own"

echo "--- private words"
# The repository's `main` is the public side; each case branches from it.
priv=$T/private
git init -q -b main "$priv" && printf 'old acme line\n' >"$priv/f" && git -C "$priv" add f && git -C "$priv" commit -qm one
private() { OUT=$(cd "$priv" && "$hookbash" "$here/core/skills/promote/private.sh" "$@" 2>"$T/err"); CODE=$? ERR=$(<"$T/err"); }
change() { # change BRANCH FILE TEXT MESSAGE: a new branch from main with one commit
  git -C "$priv" switch -q -c "$1" main && mkdir -p "$(dirname "$priv/$2")" && printf '%s\n' "$3" >"$priv/$2" && git -C "$priv" add -A && git -C "$priv" commit -qm "$4"
}
change clean g 'a general rule' 'docs: a rule'
private main
expect "without a list nothing passes" 2 "no readable list"
mkdir -p "$HOME/.config/bushido"
printf '# private words\n\n  \n' >"$HOME/.config/bushido/private-words"
private main
expect "an empty list passes nothing" 2 "holds no words"
printf '# private words\n\n  Acme  \r\nexample.test\nZ.Q' >"$HOME/.config/bushido/private-words"
private main
expect "a branch without private words passes" 0
if [[ -z $OUT ]]; then pass "it says nothing"; else fail "it printed: $OUT"; fi
change plain g 'zaq' 'docs: a rule'
private main
expect "a word is plain text, not a pattern" 0
change text g 'as we do at ACME' 'docs: a rule'
private main
expect "a word in the change is refused, whatever its case" 1 "as we do at ACME"
change message g 'a general rule' 'docs: a rule from z.q'
private main
expect "a word in a commit message is refused, the list's last line included" 1 "commits:"
change acme-rule g 'a general rule' 'docs: a rule'
private main
expect "a word in the branch name is refused" 1 "branch name:"
change file acme/g 'a general rule' 'docs: a rule'
private main
expect "a word in a file name is refused" 1 "changes:"
change author g 'a general rule' 'docs: a rule' && git -C "$priv" -c user.email=me@example.test commit -q --amend --no-edit --author='me <me@example.test>'
private main
expect "a word in an author's address is refused" 1 "me@example.test"
change undone g 'acme' 'docs: a rule' && echo fine >"$priv/g" && git -C "$priv" commit -qam 'docs: reword'
private main
expect "a word a later commit removes is still refused" 1 "acme"
git -C "$priv" switch -q -c merged clean && git -C "$priv" merge -q --no-commit --no-ff plain -X ours 2>/dev/null
echo 'an acme line' >"$priv/h" && git -C "$priv" add -A && git -C "$priv" commit -qm 'docs: merge'
private main
expect "a word a merge commit adds is refused" 1 "an acme line"
printf 'Learned at Acme\n' >"$T/description"
git -C "$priv" switch -q clean
private main "$T/description"
expect "a word in the description is refused" 1 "Learned at Acme"
private main "$T/absent"
expect "a description that cannot be read is an error" 2 "cannot read"
private nowhere
expect "an unknown base is an error" 2 "is not a commit"
private clean
expect "a branch with nothing on it is an error" 2 "nothing to check"
echo acme >"$priv/loose"
private main
expect "uncommitted changes are refused, since they would be missed" 2 "uncommitted"
rm "$priv/loose"
private
expect "no base is a usage error" 2 "usage"

echo "--- the plan check"
# A fake gh answers each issue query from issues/<number>.json.
plan=$T/plan
mkdir -p "$plan/bin" "$plan/issues"
cat >"$plan/bin/gh" <<'EOF'
#!/usr/bin/env bash
if [[ $1 == repo ]]; then echo o/r; exit; fi
for arg; do if [[ $arg == number=* ]]; then cat "$PLAN_ISSUES/${arg#number=}.json"; fi; done
EOF
chmod +x "$plan/bin/gh"
# issue NUMBER TYPE LABELS BLOCKERS [TASK...]: BLOCKERS is "NUMBER:TYPE:STATE,..." or "-", and each
# TASK is "NUMBER:STATE:BLOCKERS" with BLOCKERS as "NUMBER/PARENT/STATE,..." or "-".
issue() {
  local number=$1 type=$2 labels=$3 blockers=$4
  shift 4
  jq -n --arg n "$number" --arg type "$type" --arg labels "$labels" --arg blockers "$blockers" '
    def list: if . == "-" then [] else split(",") end;
    def page: {totalCount: length, nodes: .};
    {data: {repository: {issue: {number: ($n | tonumber), title: "T\($n)", state: "OPEN", issueType: {name: $type},
      labels: ($labels | list | map({name: .}) | page),
      blockedBy: ($blockers | list | map(split(":") | {number: (.[0] | tonumber), state: .[2], issueType: {name: .[1]}, parent: null, repository: {nameWithOwner: "o/r"}}) | page),
      subIssues: ($ARGS.positional | map(split(":") | {number: (.[0] | tonumber), state: .[1], blockedBy: (.[2] | list | map(split("/") | {number: (.[0] | tonumber), state: .[2], issueType: {name: "Task"}, parent: {number: (.[1] | tonumber)}, repository: {nameWithOwner: "o/r"}}) | page)}) | page)
    }}}}' --args "$@" >"$plan/issues/$number.json"
}
check_plan() {
  OUT=$(PATH=$plan/bin:$PATH PLAN_ISSUES=$plan/issues python3 "$here/personal/skills/graph/features.py" check "$@" 2>"$T/err")
  CODE=$?
  ERR=$(<"$T/err")
}
issue 1 Feature ready - 10:OPEN:- 11:OPEN:10/1/OPEN
issue 2 Feature ready 1:Feature:OPEN 20:OPEN:-
issue 3 Feature - 2:Feature:OPEN,1:Feature:OPEN 30:OPEN:-
check_plan 3
expect "a plan that keeps the rules passes" 0
if [[ $OUT == $'#1 ready: T1\n#2 ready: T2\n#3 not ready: T3' ]]; then pass "it lists the target after its predecessors, and what is ready"; else fail "plan order: $OUT"; fi
issue 4 Feature ready -
check_plan 4
expect "a Feature without Tasks is not ready, whatever its label" 0 "#4 not ready"
issue 5 Feature ready 12:Task:OPEN 50:OPEN:-
check_plan 5
expect "a Feature blocked by a Task is refused" 1 "Feature #5 is blocked by #12, which is not a Feature"
issue 6 Feature ready 1:Feature:OPEN 60:OPEN:10/1/OPEN
check_plan 6
expect "a Task blocked from outside its Feature is refused" 1 "#60 in Feature #6 is blocked by #10, which is not its sibling"
issue 7 Feature ready 8:Feature:OPEN 70:OPEN:-
issue 8 Feature ready 7:Feature:OPEN 80:OPEN:-
issue 9 Feature ready 8:Feature:OPEN 90:OPEN:-
check_plan 9
expect "Features that block each other are refused" 1 "in a loop: #7, #8."
issue 13 Feature ready - 130:OPEN:131/13/OPEN 131:OPEN:130/13/OPEN
check_plan 13
expect "Tasks that block each other are refused" 1 "in a loop: #130, #131."
issue 19 Feature ready - 190:OPEN:191/19/OPEN 191:OPEN:190/19/OPEN 192:OPEN:191/19/OPEN 193:OPEN:192/19/OPEN,194/19/OPEN 194:OPEN:193/19/OPEN
check_plan 19
expect "a Task between two loops is in neither" 1 "in a loop: #190, #191, #193, #194."
issue 21 Feature ready 22:Feature:OPEN 210:OPEN:-
issue 22 Feature ready 21:Feature:CLOSED 220:OPEN:-
jq '.data.repository.issue.state = "CLOSED"' "$plan/issues/21.json" >"$plan/closed.json" && mv "$plan/closed.json" "$plan/issues/21.json"
check_plan 21
expect "a closed Feature is in no loop" 0 "#21 not ready"
issue 14 Feature ready 12:Task:CLOSED,1:Feature:CLOSED 140:OPEN:10/1/CLOSED 141:CLOSED:10/1/OPEN
check_plan 14
expect "closed issues break no rule" 0
if [[ $OUT == "#14 ready: T14" ]]; then pass "a closed blocker is not a predecessor"; else fail "closed blocker listed: $OUT"; fi
issue 15 Task ready -
check_plan 15
expect "a target that is not a Feature is refused" 1 "#15 is not a Feature"
issue 16 Feature ready - 160:OPEN:-
jq '.data.repository.issue.subIssues.totalCount = 101' "$plan/issues/16.json" >"$plan/issues/17.json"
check_plan 17
expect "an issue with more links than were read is refused, not half checked" 2 "more links than"
jq '.data.repository.issue.blockedBy = {totalCount: 1, nodes: [{number: 1, state: "OPEN", issueType: {name: "Feature"}, parent: null, repository: {nameWithOwner: "x/y"}}]}' "$plan/issues/16.json" >"$plan/issues/18.json"
check_plan 18
expect "a blocker in another repository is refused" 1 "another repository"
check_plan 404
expect "an issue that cannot be read is an error" 2 "#404"
check_plan
expect "no issue number is a usage error" 2 "usage"

echo "--- the feature graph"
# A fake gh answers the query for every Feature from pages.json, and the one for a single Feature from details.json.
graph=$T/graph
mkdir -p "$graph/bin"
cat >"$graph/bin/gh" <<'EOF'
#!/usr/bin/env bash
if [[ $1 == repo ]]; then echo o/r; elif [[ " $* " == *" number="* ]]; then cat "$(dirname "$GRAPH_PAGES")/details.json"; else cat "$GRAPH_PAGES"; fi
EOF
chmod +x "$graph/bin/gh"
# draw ISSUE...: run `features.py draw` over these issues and set DATA to what its page draws. An ISSUE is
# "NUMBER TYPE LABELS DONE/TOTAL BLOCKERS [REASON]", with BLOCKERS as "NUMBER:STATE[:REPO],..." or "-",
# and the REASON it was closed for, if it is not open.
draw() {
  jq -n '
    def list: if . == "-" then [] else split(",") end;
    def page: {totalCount: length, nodes: .};
    [$ARGS.positional[] | split(" ") | {number: (.[0] | tonumber), title: "T\(.[0])", url: "u\(.[0])", issueType: {name: .[1]}, milestone: null,
      state: (if .[5] then "CLOSED" else "OPEN" end), stateReason: .[5],
      labels: (.[2] | list | map({name: .}) | page),
      subIssuesSummary: (.[3] | split("/") | {completed: (.[0] | tonumber), total: (.[1] | tonumber)}),
      blockedBy: (.[4] | list | map(split(":") | {number: (.[0] | tonumber), state: .[1], repository: {nameWithOwner: (.[2] // "o/r")}}) | page)}]
    | map({data: {repository: {issues: {nodes: [.]}}}})' --args "$@" >"$graph/pages.json"
  redraw
}
redraw() {
  rm -f "$graph/out.html"
  OUT=$(PATH=$graph/bin:$PATH GRAPH_PAGES=$graph/pages.json python3 "$here/personal/skills/graph/features.py" draw "$graph/out.html" 2>"$T/err")
  CODE=$?
  ERR=$(<"$T/err")
  DATA=$(sed -n 's/.*id="data">\(.*\)<\/script>.*/\1/p' "$graph/out.html" 2>/dev/null)
}
# drawn NAME FILTER EXPECTED: the jq FILTER over the page's features gives EXPECTED.
drawn() {
  local got
  got=$(jq -r ".features | $2" <<<"$DATA" 2>&1)
  if [[ -n $DATA && $got == "$3" ]]; then pass "$1"; else fail "$1: got '$got', not '$3'"; fi
}
states='map(.state + (if .blocked then "!" else "" end) + (if .plannable then "+" else "" end)) | join(" ")'
links='map("\(.number)<\(.by | join(","))") | join(" ")'
draw "3 Feature - 0/0 1:OPEN,2:OPEN" "2 Feature - 0/0 1:OPEN" "1 Feature - 0/0 -" "4 Task - 0/0 -"
expect "a repository's Features are drawn" 0
drawn "a link that a longer path implies is left out, and so are Tasks" "$links" "1< 2<1 3<2"
drawn "every direct open blocker is still listed, and only those" 'map("\(.number)<\(.direct | join(","))") | join(" ")' "1< 2<1 3<1,2"
draw "1 Feature ready 0/2 -" "2 Feature ready 0/0 -" "3 Feature ready 0/2 1:OPEN" "4 Feature ready 1/2 1:OPEN" "5 Feature ready 0/2 9:CLOSED"
drawn "each Feature's state follows its label and Tasks, and an open blocker blocks it" "$states" "ready design+ ready! active! ready"
draw "1 Feature ready 1/2 -" "2 Feature ready 0/2 1:OPEN" "3 Feature - 0/0 2:OPEN" "4 Feature - 0/0 3:OPEN" "5 Feature ready 0/2 3:OPEN" "6 Feature - 0/0 5:OPEN" "7 Feature - 0/0 1:OPEN,8:OPEN" "8 Task ready 0/2 -"
drawn "a Feature can be planned once everything it waits on is planned" "$states" "active ready! design!+ design! ready! design! design!"
draw "1 Feature - 0/0 2:OPEN,3:OPEN" "2 Feature - 0/0 3:OPEN" "3 Feature - 0/0 2:OPEN" "4 Feature - 0/0 1:OPEN"
drawn "a loop is marked, but not what waits on it" 'map(select(.loop) | .number) | join(" ")' "2 3"
drawn "every link into a loop is drawn" "$links" "1<2,3 2<3 3<2 4<1"
draw "1 Feature ready 2/2 - COMPLETED" "2 Feature ready 1/2 1:CLOSED" "3 Feature - 0/0 1:CLOSED,2:OPEN" "4 Feature - 0/0 1:CLOSED NOT_PLANNED" "5 Task - 0/0 - COMPLETED"
drawn "a closed Feature is not among the open ones" "$links" "2< 3<2"
drawn "a closed Feature blocks nothing" "$states" "active design!+"
if [[ $(jq -c '.done | map([.number, .state, .blocked, .plannable, .done, .total])' <<<"$DATA") == '[[1,"done",false,false,2,2]]' ]]; then pass "a Feature closed as completed is done, and one closed as not planned is left out"; else fail "the done Features are wrong: $DATA"; fi
draw "1 Feature ready 2/2 - COMPLETED" "2 Feature ready 2/2 1:CLOSED COMPLETED" "3 Feature - 0/0 1:CLOSED,2:CLOSED" "4 Feature - 0/0 2:CLOSED,3:OPEN"
if [[ $(jq -r '.features + .done | sort_by(.number) | map("\(.number)<\(.byAll | join(","))") | join(" ")' <<<"$DATA") == "1< 2<1 3<2 4<3" ]]; then pass "the links among open and done Features leave out what a longer path implies"; else fail "the links with done Features are wrong: $DATA"; fi
draw "1 Feature - 0/0 7:OPEN,8:OPEN:x/y,2:OPEN:x/y" "2 Feature - 0/0 -" "7 Task - 0/0 -"
drawn "a blocker that is not one of the Features is named" '.[0] | .blocked, .plannable, (.other | join(" "))' $'true\nfalse\n#7 x/y#8 x/y#2'
jq '.[0].data.repository.issues.nodes[0].title = "a </script> & \\ b"' "$graph/pages.json" >"$graph/hostile.json" && mv "$graph/hostile.json" "$graph/pages.json"
redraw
drawn "a title cannot close the page's script" '.[0].title' 'a </script> & \ b'
if [[ $(grep -c '</script>' "$graph/out.html") == 2 ]]; then pass "the page holds only its own scripts"; else fail "the page has $(grep -c '</script>' "$graph/out.html") lines that close a script"; fi
jq '.[0].data.repository.issues.nodes[0].blockedBy.totalCount = 51' "$graph/pages.json" >"$graph/more.json" && mv "$graph/more.json" "$graph/pages.json"
redraw
expect "an issue with more links than were read is refused, not half drawn" 2 "more links"
if [[ -e $graph/out.html ]]; then fail "a refused graph left a page"; else pass "a refused graph leaves no page"; fi
echo 'not json' >"$graph/pages.json"
redraw
expect "an answer that cannot be read is an error" 2 "features.py: cannot read"
OUT=$(python3 "$here/personal/skills/graph/features.py" draw 2>"$T/err"); CODE=$? ERR=$(<"$T/err")
expect "no output file is a usage error" 2 "usage"
draw "1 Feature - 0/0 -"
OUT=$(PATH=$graph/bin:$PATH GRAPH_PAGES=$graph/pages.json python3 "$here/personal/skills/graph/features.py" draw "$graph/missing/out.html" 2>"$T/err"); CODE=$? ERR=$(<"$T/err")
expect "a page that cannot be written is an error" 2 "cannot write"

echo "--- a feature's details"
# details ISSUE...: run `features.py details` over a Feature with these sub-issues, each written as `draw` takes
# it, and set OUT to what it prints.
details() {
  draw "$@"
  jq '{data: {repository: {issue: {number: 9, issueType: {name: "Feature"}, bodyHTML: "<p>why</p>",
    subIssues: ([.[].data.repository.issues.nodes[] | . + {bodyHTML: "<p>\(.title)</p>", repository: {nameWithOwner: "o/r"}}] | {totalCount: length, nodes: .})}}}}' "$graph/pages.json" >"$graph/details.json"
  redetail 9
}
redetail() {
  OUT=$(PATH=$graph/bin:$PATH GRAPH_PAGES=$graph/pages.json python3 "$here/personal/skills/graph/features.py" details "$@" 2>"$T/err")
  CODE=$?
  ERR=$(<"$T/err")
}
# detailed NAME FILTER EXPECTED: the jq FILTER over the details gives EXPECTED.
detailed() {
  local got
  got=$(jq -r "$2" <<<"$OUT" 2>&1)
  if [[ -n $OUT && $got == "$3" ]]; then pass "$1"; else fail "$1: got '$got', not '$3'"; fi
}
details "5 Task - 0/0 - COMPLETED" "3 Task - 0/0 5:CLOSED" "4 Task human 0/0 3:OPEN,5:CLOSED" "2 Bug - 0/0 7:OPEN,8:OPEN:x/y" "6 Task - 0/0 5:CLOSED NOT_PLANNED"
expect "a Feature's details are read" 0
detailed "they hold its description and its Tasks', in GitHub's order" '.body, (.tasks | map("\(.number)\(.body)") | join(" "))' $'<p>why</p>\n5<p>T5</p> 3<p>T3</p> 4<p>T4</p> 2<p>T2</p> 6<p>T6</p>'
detailed "a Task is next once nothing open blocks it" '.tasks | map(.state) | join(" ")' "done next waiting waiting dropped"
detailed "a link that a longer path implies is left out among Tasks too" '.tasks | map("\(.number)<\(.by | join(","))") | join(" ")' "5< 3<5 4<3 2< 6<"
detailed "a blocker that is not one of the Tasks is named" '.tasks[3].other | join(" ")' "#7 x/y#8"
detailed "a Task for a person and a Bug are told apart" '.tasks | map(.type + (if .human then "!" else "" end)) | join(" ")' "Task Task Task! Bug Task"
details
detailed "a Feature with no Tasks has details" '.tasks | length' 0
details "1 Task - 0/0 -"
cp "$graph/details.json" "$graph/one.json"
jq '.data.repository.issue.subIssues.totalCount = 101' "$graph/one.json" >"$graph/details.json"
redetail 9
expect "a Feature with more Tasks than were read is refused, not half shown" 2 "more"
jq '.data.repository.issue.subIssues.nodes[0].repository.nameWithOwner = "x/y"' "$graph/one.json" >"$graph/details.json"
redetail 9
expect "a Task in another repository is refused, since its number could be another Task's" 2 "x/y#1"
jq '.data.repository.issue.issueType.name = "Task"' "$graph/one.json" >"$graph/details.json"
redetail 9
expect "an issue that is not a Feature has no details" 2 "not a Feature"
redetail nine
expect "a Feature is named by its number" 2 "usage"

echo "--- the live feature graph"
# The real gh finds the repository through git, so it needs a folder that still exists.
sed 's|echo o|git rev-parse --git-dir >/dev/null \&\& echo o|' "$graph/bin/gh" >"$graph/gh" && cat "$graph/gh" >"$graph/bin/gh"
clone=$(project '')
git -C "$clone" commit -q --allow-empty -m one && git -C "$clone" worktree add -q "$graph/worktree"
# serve [OPTION...]: run serve.py over pages.json, for a run that ends by itself.
serve() {
  OUT=$(cd "$clone" && PATH=$graph/bin:$PATH GRAPH_PAGES=$graph/pages.json python3 "$here/personal/skills/graph/serve.py" --no-open "$@" 2>"$T/err")
  CODE=$?
  ERR=$(<"$T/err")
}
# get PATH [CURL-OPTION...]: ask the running server; sets CODE to the HTTP status and OUT to the body.
get() {
  CODE=$(curl -s -m 20 -o "$graph/body" -w '%{http_code}' "${@:2}" "$url$1")
  OUT=$(<"$graph/body") ERR=''
}
echo 'not json' >"$graph/pages.json"
serve --port 0
expect "a graph that cannot be drawn is not served" 2 "serve.py: cannot read"
draw "1 Feature ready 0/2 -"
(cd "$graph/worktree" && PATH=$graph/bin:$PATH GRAPH_PAGES=$graph/pages.json exec python3 "$here/personal/skills/graph/serve.py" --no-open --port 0) >"$graph/log" 2>&1 &
server=$!
trap 'kill "$server" 2>/dev/null; rm -rf "$T"' EXIT
url=''
for _ in {1..100}; do
  url=$(grep -o 'http://localhost:[0-9]*' "$graph/log") && break
  sleep 0.1
done
get /
expect "the server gives the page" 200 '"done":0,"total":2'
draw "1 Feature ready 1/2 -"
get /
expect "the page comes at once, as last read" 200 '"done":0,"total":2'
get /fresh
expect "a fresh page is read from GitHub" 200 '"done":1,"total":2'
get /
expect "the page then holds what was read" 200 '"done":1,"total":2'
get / -H 'Host: evil.example'
expect "a page on another site cannot read the graph through its own name" 403
details "1 Task - 0/0 -"
get /feature/9
expect "a Feature's details are served" 200 '"body":"<p>T1</p>"'
get /feature/9 -H 'Host: evil.example'
expect "a page on another site cannot read them either" 403
echo 'not json' >"$graph/details.json"
get /feature/9
expect "details that cannot be read say why" 502 "cannot read issue #9"
draw "1 Feature ready 1/2 -"
get /feature/9x
expect "only a number names a Feature" 404
get /other
expect "nothing else is served" 404
serve --port "${url##*:}"
expect "a second server for the repository points at the first" 0 "$url"
cp "$graph/bin/gh" "$graph/gh" && sed 's|o/r|o/other|' "$graph/gh" >"$graph/bin/gh"
serve --port "${url##*:}"
expect "a port that something else holds is an error" 2 "--port"
cp "$graph/gh" "$graph/bin/gh"
git -C "$clone" worktree remove "$graph/worktree"
get /fresh
expect "the server outlives the worktree it was started in" 200 '"done":1,"total":2'
echo 'not json' >"$graph/pages.json"
get /fresh
expect "a refresh that fails says why" 502 "cannot read the issues of o/r"
get /
expect "a refresh that fails keeps the last page" 200 '"done":1,"total":2'
kill "$server"

finish
