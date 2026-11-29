# ADR 0015 — The installer deletes the files an earlier version installed, after a backup

- **Status:** Accepted
- **Date:** 2026-11-28

## Context
The shell version of bushido installed its hooks as scripts in `~/.claude/hooks/`. The binary replaced them (ADR 0011), and the settings merge already removes their registrations (ADR 0007), so the scripts are dead. The installer only warned about them, leaving the deletion to you. ADR 0007 lists what the installer may change and does not cover deletion.

## Decision
When `bushido update` or `bushido add` updates the user layer, it deletes each file in its `OBSOLETE_USER_FILES` list that exists under `~/.claude`, after copying it to the run's backup directory. The list names every file an earlier version installed and this one does not, and entries are only ever added. A directory is removed when this run deleted files from it and nothing else is left in it. A symbolic link is never removed. `--dry-run` reports each deletion and writes nothing.

## Alternatives
- **Keep warning:** each user deletes the same files by hand, and many never do.
- **Delete only a script whose contents match a shipped version:** needs every past version embedded. The backup already keeps an edited script.
- **Record every installed file and delete what the new version no longer ships (dpkg's file list):** more general, but the scripts were installed before any record existed, so the list is needed anyway.

## Consequences
A local edit to an obsolete script is gone from `~/.claude`. The backup keeps it. Retiring a shipped user file means adding it to the list.
Revisit when: a second file is retired from the user layer, at which point a record of installed files may cost less than the list.
