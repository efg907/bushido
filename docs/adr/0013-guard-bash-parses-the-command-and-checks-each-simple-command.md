# ADR 0013 — `guard-bash` parses the command and checks each simple command

- **Status:** Accepted; ADR 0020 adds `git commit -n`
- **Supersedes:** ADR 0002
- **Date:** 2026-11-28

## Context
Permission rules match command text, and the text can be reshaped to get around them (`git -C . push -f`, `sh -c "…"`). A commit message that merely mentions `--no-verify` must not be blocked. Matching regular expressions against the text with quoted strings removed fixed the second problem and left the first: `sh -c "git push -f"` passed, `rm -rf "$HOME"` passed, and a quoted string that spanned lines was matched.

## Decision
`guard-bash` is a PreToolUse hook on Bash that parses the command with `brush-parser` and checks every simple command it finds, with quoting resolved: in pipelines, lists, subshells, brace groups, `if`, `for`, `while` and `case` bodies, function bodies, redirect targets, process substitutions, command substitutions, and scripts passed to `sh`, `bash`, `zsh`, `dash` or `ksh` with `-c` or to `eval`, up to 16 levels deep. It exits 2 for:

- an argument equal to `--no-verify`;
- `push` followed by `-f` or `--force` (not `--force-with-lease`);
- `reset` followed by `--hard`;
- `rm`, by any path, with a recursive flag (`-r`, `-R`, or `--recursive`) and an argument that is `/`, `~` or `$HOME` with optional trailing slashes, quoted or not.

A command is matched wherever it appears in the argument vector, so `sudo git push -f` is caught. A command that cannot be parsed, or that nests deeper than the limit, is refused with the reason (ADR 0012). It is a second layer, not the security boundary.

## Alternatives
- **Permission rules alone:** sidestepped by `git -C . push -f` and by `sh -c`.
- **Regular expressions over text with quoted strings removed:** the previous design, with the holes above.
- **A different parser:** `tree-sitter-bash` has no typed AST of commands, and `yash-syntax` is GPL-3.0.

## Consequences
A word the shell resolves at run time (`$DIR`, `$(…)` output) is not known, so `rm -rf $DIR` passes. A shell construct `brush-parser` does not understand blocks the command until it is written more simply. `tests/probe.sh` does not cover this hook; `cargo fuzz` does (`just fuzz`).
Measured on 2026-11-28 over the 1,955 distinct Bash commands in the author's Claude Code transcripts: 1,954 passed, none was refused as unparseable, and one was refused, a real `git push --force --dry-run`.
Revisit when: a command Claude commonly runs is refused as unparseable, or a bypass is found.
