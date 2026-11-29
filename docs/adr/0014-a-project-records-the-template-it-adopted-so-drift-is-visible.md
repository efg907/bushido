# ADR 0014 — A project records the template it adopted, so drift is visible

- **Status:** Accepted
- **Date:** 2026-11-28

## Context
The installer copies each project template only when the file is absent and never overwrites it afterwards (ADR 0007). The templates then change with bushido, and nothing says so: the only way to see drift is to diff by hand against the repository. Comparing a project file with the current template cannot answer the question either, because `AGENTS.md` and `.claude/invariants.md` are meant to be filled in and always differ. Seeing what the template changed since adoption needs the version that was adopted. The binary embeds only the current templates, not their history.

## Decision
A project keeps `.claude/bushido-adopted.json`, committed with the project, holding a `format` number and the full text of each template, keyed by its path, as it was when the project adopted it. A binary keeps the keys and template names it does not know through a load and a save, so teammates on different versions do not clobber each other, and refuses a record whose `format` is newer than its own. Adding a key keeps the `format`; changing what a key means raises it. `bushido add` and `bushido update` record a template when they write the file or find it identical to the template. `bushido adopt <dir> <template>…` records the current template after you reconcile a file by hand. Each template is in one state:

| State | The file | Since adoption, the template |
| --- | --- | --- |
| `missing` | is absent | — |
| `current` | equals the template | — |
| `edited` | differs | has not changed |
| `behind` | equals the adopted text | changed |
| `diverged` | differs from both | changed |
| `untracked` | differs, and no adoption is recorded | — |

`bushido status [dir]` prints the states. `bushido diff [dir] [template]…` prints, for `behind` and `diverged`, what the template changed since adoption, and for `untracked`, the difference between the file and the template, as a patch with `a/` and `b/` paths: `bushido diff <dir> <template> | git -C <dir> apply` takes a `behind` change. `bushido add` and `bushido update` warn about `diverged`, and count the `untracked`. What happens to a `behind` file is ADR 0017.

## Alternatives
- **Diff the file against the current template:** always reports the filled-in files, so real drift is lost in the noise.
- **Record a hash of the adopted template:** tells you that the template changed but not how, and needs a hashing dependency.
- **Copies of the adopted files under `.claude/`:** Claude Code may load a nested `CLAUDE.md`, and `guard-oracle` would ask before every change to the copied `justfile`.

## Consequences
The record is a few kilobytes of JSON that changes only when a template is adopted. A project adopted before this record existed starts `untracked` until `bushido adopt` runs.
Revisit when: the templates are rendered from variables, which makes the adopted text a function of the answers, as in copier.
