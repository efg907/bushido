# Invariants (re-injected after compaction)

- The layers in `crates/bushido/user/` and `crates/bushido/project/` reach every machine and project on its next `bushido update`.
- A guard that cannot parse its input refuses (ADR 0012).
- No test touches the real `~/.claude`.
- Commit messages follow Conventional Commits, and a change that breaks the command line, a flag or a record format is marked `!` (ADR 0019, ADR 0020).
