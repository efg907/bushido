---
name: graph
description: Draw a repository's open Features and what blocks them, by milestone, as a page made from its GitHub issues. Use when asked for the feature or dependency graph, what blocks what, or what to plan or build next.
---

Run `${CLAUDE_SKILL_DIR}/serve.py --no-open` in the repository, in the background. It reads GitHub, then prints the page's address, which stays the same for each repository; if the graph is already served there, it says so and exits. Show the owner that address: open it in the browser pane if there is one, and give the link either way. Each load of the page reads GitHub again, so to refresh it, reload it. Clicking a Feature opens the graph of its Tasks, its description and theirs, also read from GitHub then; the button in its corner highlights everything it waits on and everything that waits on it. Leave the server running, and say that it stops with this session: the owner can run the same command in a terminal to keep it.

Then say in a few lines what it shows, reading the data in `<script id="data">` of the page at `<address>/fresh`, where `features` holds the open Features and `done` the completed ones, which the page shows unless the owner turns "Done" off in the legend:

- which Features have a Task done (`active`), which are planned and unblocked (`ready` and not `blocked`, some of them with a first Task under way), which are planned but `blocked`, and which `/bushido:plan` can take now (`plannable`);
- which Feature to take next: the unblocked one that the most others wait on, directly or through others (`by` leaves out links that a longer path implies), unless the owner's milestones say otherwise;
- what is wrong: a loop, or a Feature that waits on something that is not a Feature here (`other`). `${CLAUDE_SKILL_DIR}/features.py check <feature>` says how to fix each. Change no issue without the owner's yes.
