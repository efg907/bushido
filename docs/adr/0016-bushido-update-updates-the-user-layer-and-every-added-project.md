# ADR 0016 — `bushido update` updates the user layer and every project added to it

- **Status:** Accepted
- **Date:** 2026-11-28

## Context
`bushido install [dir]` installed the user layer and, given a directory, one project layer. After upgrading bushido you had to remember every project that uses it and re-run the install in each. Nothing on the machine records which projects those are. Claude Code's `~/.claude/projects/` names its directories by mangled path, so the path cannot be recovered from the name, and it lists every project Claude Code has opened, not the ones that use bushido. Cargo runs nothing after `cargo install`, so the binary cannot set up the user layer as it is installed.

## Decision
Three commands write the layers, and each sets up the user layer when the machine has none:

- `bushido add [dir]` sets up a project layer and adds the project's canonical path to `~/.claude/bushido.json`. It touches an existing user layer not at all.
- `bushido update` upgrades bushido (ADR 0018), then updates the user layer and every listed project, from any directory. `--user` limits it to the user layer. `--project <p>` limits it to one listed project and does not upgrade; the project is named by path or by the last component of its path, a listed directory winning over a name so that an unrelated directory of that name where you stand does not hide it, and a name that matches several is refused. A failing project is reported and the rest still run, and the command then fails, naming each project that failed. A listed project whose directory is gone is skipped by a plain `update` and refused by `update --project`, either way with the `bushido remove` to run.
- `bushido remove <p>` takes a project off the list and leaves its files alone.

`~/.claude/bushido.json` holds the version that last updated the user layer (ADR 0019) and the projects, as absolute paths only. It has a `format` number and keeps keys it does not know, like the record of adopted templates (ADR 0014). Both are written to a temporary file and renamed into place, and only when they change.

## Alternatives
- **A separate `bushido install` for the first setup:** a second command for what `update` does anyway, and the one a new machine must not forget.
- **Find the projects by scanning the disk:** slow, and it cannot tell a project that uses bushido from a copy of one.
- **Keep the list in each project:** an update from anywhere still needs to find the projects.

## Consequences
Moving or renaming a repository leaves a stale entry until `bushido remove`. Every project's backups from one run share `~/.claude/backups/bushido-<unix time>/`, under `projects/<absolute path>/`.
Revisit when: Claude Code records project roots in a form bushido can read.
