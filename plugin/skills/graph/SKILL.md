---
name: graph
description: Draw a repository's open Features and what blocks them, by milestone, as a page made from its GitHub issues. Use when asked for the feature or dependency graph, what blocks what, or what to plan or build next.
---

Run `${CLAUDE_SKILL_DIR}/graph.sh <directory>/index.html` in the repository, with the directory a new one outside it, such as in the scratchpad: the page is a snapshot, made again when needed and never committed. Drawing it needs the network.

Serve that directory, which holds only the page, in the background: `python3 -u -m http.server 0 --bind 127.0.0.1 --directory <directory>` takes a free port and prints it. Show the owner `http://localhost:<port>`: open it in the browser pane if there is one, and give the link either way. Leave the server running. To refresh the graph, write the same file again and reload.

Then say in a few lines what it shows, reading the data in the page's `<script id="data">`:
- which Features are being built (`active`), which can be built now (`ready` and not `blocked`), which are planned but `blocked`, and which `/bushido:plan` can take now (`plannable`);
- which Feature to take next: the unblocked one that the most others wait on, directly or through others (`by` leaves out links that a longer path implies), unless the owner's milestones say otherwise;
- what is wrong: a loop, or a Feature that waits on something that is not a Feature here (`other`). `/bushido:plan` says how each is fixed. Change no issue without the owner's yes.
