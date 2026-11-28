---
name: adr
description: Record an architecture decision in docs/adr/. Use when a choice constrains future work, rejects a plausible alternative, or would surprise a future reader.
---

1. If `docs/adr/README.md` has a template or rules, follow them and use the format below only
   for what they leave open.
2. Find the next number from files that start with four digits, not from the index:
   `fd -e md '^[0-9]{4}-' docs/adr | sort | tail -1` (start at 0001).
3. Everything the ADR relies on that can be checked now is checked before it is written:
   versions, licences, behaviour, measurements. Do not write "not verified" for something
   you could have verified.
4. Write `docs/adr/NNNN-kebab-title.md`. One ADR records one decision, and its title states
   that decision as a claim ("The watcher rescans a whole root after it has been quiet"),
   not a topic ("Watcher design"). Many steps need no ADR: write one only when later work will
   cite it.

```markdown
# ADR NNNN — Title stated as the decision

- **Status:** Proposed | Accepted | Superseded by ADR NNNN
- **Date:** YYYY-MM-DD

## Context
The forces: the facts and constraints that make a decision necessary, as verified now.

## Decision
What we do, in the present tense, specific enough to check a change against.

## Alternatives
Each option really considered, and the specific reason it lost. Not the history of earlier
plans: what we used to do belongs in the log, not here.

## Consequences
What it costs, what it rules out, what must now stay true.
Revisit when: <the condition under which this should be reconsidered>.

## Currently unverifiable
Only when something is. Each claim that matters and cannot be checked today, and what
would settle it.
```

5. An ADR is not final until it is merged to the main branch. Until then edit or delete it
   freely so that it states the best current plan, and record no history of how you got there.
   After the merge, change course with a new ADR and mark the old one `Superseded by ADR NNNN`.
6. If the project keeps an index of ADRs, add the row.
7. Keep it under one screen. Cite it from the code it governs, for example `// ADR 0007`.
   A citation is a good comment: it points at a reason the code cannot show.
