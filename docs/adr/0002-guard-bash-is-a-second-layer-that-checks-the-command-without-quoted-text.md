# ADR 0002 — `guard-bash` is a second layer that checks the command with quoted text removed

- **Status:** Superseded by ADR 0013
- **Date:** 2026-11-28

## Context
Permission rules match command text, and the text can be reshaped to get around them (`git -C . push -f`, `sh -c "…"`). A commit message that merely mentions `--no-verify` must not be blocked.

## Decision
`guard-bash` is a PreToolUse hook on Bash that exits 2 for `--no-verify`, a force push (`-f` or `--force`, not `--force-with-lease`), `reset --hard`, and a recursive `rm` of `/`, `~` or `$HOME`. It matches against the command with heredoc bodies and then single- and double-quoted strings removed, line by line, using POSIX character classes so the patterns behave the same on macOS and Linux. It is a second layer, not the security boundary.

## Alternatives
- **Permission rules alone:** sidestepped by `git -C . push -f` and by `sh -c`.
- **Match the raw command:** blocks a commit message that only mentions a flag.
- **Parse the shell properly:** the right fix for the holes below. Not done in bash.

## Consequences
`sh -c "…"` passes, because its quoted body is stripped. A quoted string that spans lines is not removed, so its content is still matched.
Revisit when: the hooks move to a language with a maintained shell parser.
