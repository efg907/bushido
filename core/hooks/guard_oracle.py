#!/usr/bin/env python3
"""Ask before an edit weakens the oracle. guard-oracle.sh runs this.

In a test, that is a line removed or changed, or a skip marker added: new tests and new assertions
are free. In a gate file, it is any change. A project lists more test paths in
`.claude/oracle-paths`, one Python regular expression per line, matched ignoring case against the
path from the project root; `#` starts a comment line.

Usage: guard_oracle.py ROOT FILE   Reads the hook's input on stdin.
"""

import json
import os
import re
import sys
from collections import Counter
from pathlib import Path

GATE = re.compile(
    r"""
    (^|/)\.?justfile$
    | (^|/)\.(github/workflows|azuredevops|circleci)/
    | (^|/)(
        azure-pipelines[^/]*\.ya?ml
        | \.gitlab-ci\.ya?ml
        | \.pre-commit-config\.ya?ml
        | prek\.toml
        | \.?(deny|clippy|rustfmt)\.toml
        | \.cargo/mutants\.toml
        | \.claude/settings(\.local)?\.json
        | \.claude/oracle-paths
      )$
    """,
    re.VERBOSE | re.IGNORECASE,
)
TEST = re.compile(
    r"""
    (^|/)(tests?|__tests__|spec)/
    | (^|/)tests\.rs$
    | _test\.[^/]+$
    | \.(test|spec)\.[^/]+$
    | (^|/)(test_[^/]+|conftest)\.py$
    """,
    re.VERBOSE | re.IGNORECASE,
)
# A line that switches tests off, or focuses on some and so switches off the rest.
SKIP = re.compile(
    r"""
    ^\#\[(cfg_attr\(.*\b)?ignore
    | ^\#!?\[cfg\((?!test\))
    | \bpytest\.(mark\.)?(skip|xfail)
    | @unittest\.skip
    | \.skipTest\(
    | \b(it|test|describe)\.(skip|only|todo)\b
    | ^(x(it|test|describe)|f(it|describe))\(
    | \bt\.Skip(f|Now)?\(
    """,
    re.VERBOSE,
)
INLINE_TESTS = "#[cfg(test)]"


class Refused(Exception):
    """The guard cannot tell, so the edit is blocked, with the reason."""


def listed(root: Path, path: str) -> bool:
    """Whether the project lists this path in .claude/oracle-paths."""
    paths = root / ".claude/oracle-paths"
    if not paths.exists():
        return False
    if not (paths.is_file() and os.access(paths, os.R_OK)):
        raise Refused(
            f"{paths} exists but is not a readable file, so the project's protected paths cannot be read. "
            "Make it a file of regular expressions, one per line, or remove it"
        )
    found = False
    # Every line is checked on every call, so a bad one is never hidden.
    for number, line in enumerate(read(paths).split("\n"), 1):
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        try:
            # Python reads `[[:digit:]]` as something else, so the line would silently match nothing.
            if re.search(r"\[:\w+:\]", line):
                raise re.PatternError("write a POSIX class such as [[:digit:]] the Python way, such as \\d")
            found |= re.search(line, path, re.IGNORECASE) is not None
        except re.PatternError as error:
            raise Refused(
                f"line {number} of {paths} is not a Python regular expression ({line}: {error}), so the "
                "project's protected paths cannot be checked. Fix or remove that line"
            ) from error
    return found


def read(file: Path) -> str:
    """The file's text, with `\\n` line endings, as an edit gives its own."""
    return unix(file.read_bytes().decode(errors="replace"))


def unix(text: str) -> str:
    return text.replace("\r\n", "\n")


def lines(text: str) -> Counter[str]:
    return Counter(line for raw in text.split("\n") if (line := raw.strip()))


def skips(text: Counter[str]) -> int:
    return sum(count for line, count in text.items() if SKIP.search(line))


def weakens(before: str, after: str) -> bool:
    """Whether a line of `before` is missing from `after`, counting repeats, or `after` adds a skip."""
    old, new = lines(before), lines(after)
    return not old <= new or skips(new) > skips(old)


def inline_tests(text: str) -> str:
    """The `#[cfg(test)]` of a Rust file and what follows it."""
    return text[text.find(INLINE_TESTS) :] if INLINE_TESTS in text else ""


def edit_weakens(call: dict[str, str], current: str, inline: bool) -> bool:
    guarded = inline_tests(current) if inline else current
    if "content" in call:
        content = unix(call["content"])
        return weakens(guarded, inline_tests(content) if inline else content)
    old = unix(call.get("old_string") or "")
    return (old in guarded or INLINE_TESTS in old) and weakens(old, call.get("new_string") or "")


def reason(root: Path, file: Path, call: dict[str, str]) -> str | None:
    """Why this edit needs the owner's yes, or None if it is free."""
    path = str(file).removeprefix(f"{root}/")
    if path.endswith(".md"):
        return None
    if GATE.search(path):
        return f"Changes the gate ({path}). State why the gate is wrong."
    inline = not (TEST.search(path) or listed(root, path))
    if inline and not path.lower().endswith(".rs"):
        return None
    if not edit_weakens(call, read(file), inline):
        return None
    return (
        f"Weakens the oracle ({path}): removes or changes a line of a test, or adds a skip. "
        "State why the existing assertion is wrong."
    )


def main() -> int:
    root, file = map(Path, sys.argv[1:])
    try:
        why = reason(root, file, json.load(sys.stdin)["tool_input"])
    except (Refused, OSError) as error:
        print(f"bushido: {error}", file=sys.stderr)
        return 2
    if why:
        decision = {"hookEventName": "PreToolUse", "permissionDecision": "ask", "permissionDecisionReason": why}
        print(json.dumps({"hookSpecificOutput": decision}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
