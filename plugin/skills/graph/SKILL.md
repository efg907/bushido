---
name: graph
description: Draw a repository's open Features and what blocks them, by milestone, as a page made from its GitHub issues. Use when asked for the feature or dependency graph, what blocks what, or what to plan or build next.
---

Run `${CLAUDE_SKILL_DIR}/graph.sh <output.html>` in the repository, with the output outside it, such as in the scratchpad: the page is a snapshot, made again when needed and never committed. Drawing it needs the network.

Show the owner the page: send the file with `SendUserFile` and `display: "render"`, or give its path where there is no such tool.

Then say in a few lines what it shows, reading the data in the page's `<script id="data">`:
- which Features are started, which can be built now (`ready`), which are planned but blocked (`planned`), and which `/bushido:plan` can take now (`free`);
- which Feature to take next: the unblocked one that the most others wait on, directly or through others (`by` leaves out links that a longer path implies), unless the owner's milestones say otherwise;
- what is wrong: a loop, or a Feature that waits on something that is not a Feature here (`other`). `/bushido:plan` says how each is fixed. Change no issue without the owner's yes.
