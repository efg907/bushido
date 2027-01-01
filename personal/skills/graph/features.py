#!/usr/bin/env python3
"""A repository's Features and Tasks on GitHub: how they block each other, and whether a plan holds.

  features.py check FEATURE     check the plan of a Feature and of everything it waits on
  features.py draw OUTPUT.html  draw every Feature, the completed ones too, by milestone, as one page
  features.py details FEATURE   one Feature's description and its Tasks, as JSON

Run it in a clone. `check` prints one line for each Feature, blockers first, saying whether it is
ready: open, labeled `ready` and split into Tasks. It exits 1 on a plan that breaks a rule. All exit
2, writing nothing, when they cannot read every issue and link.
"""

import argparse
import datetime as dt
import json
import subprocess
import sys
from collections.abc import Iterable
from graphlib import TopologicalSorter
from pathlib import Path
from typing import Any

# An issue as GitHub's GraphQL returns it.
type Issue = dict[str, Any]
# The numbers of the issues that block each issue.
type Blockers = dict[int, list[int]]


class Unreadable(Exception):
    """GitHub's answer is missing or not whole, so nothing can be said about it."""


# Reading GitHub

ONE_PLAN = """query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) { issue(number: $number) {
  number title state issueType { name }
  labels(first: 100) { totalCount nodes { name } }
  blockedBy(first: 50) { totalCount nodes { number state issueType { name } repository { nameWithOwner } } }
  subIssues(first: 100) { totalCount nodes { number state
    blockedBy(first: 50) { totalCount nodes { number state parent { number } repository { nameWithOwner } } } } }
} } }"""

EVERY_FEATURE = """query($owner: String!, $name: String!, $endCursor: String) { repository(owner: $owner, name: $name) {
  issues(first: 100, after: $endCursor, filterBy: {type: "Feature"}) { pageInfo { hasNextPage endCursor } nodes {
    number title url state stateReason issueType { name } milestone { number title }
    labels(first: 100) { totalCount nodes { name } }
    subIssuesSummary { completed total }
    blockedBy(first: 50) { totalCount nodes { number state repository { nameWithOwner } } }
} } } }"""

ONE_IN_DETAIL = """query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) { issue(number: $number) {
  issueType { name } bodyHTML
  subIssues(first: 100) { totalCount nodes {
    number title url state stateReason bodyHTML issueType { name } repository { nameWithOwner }
    labels(first: 100) { totalCount nodes { name } }
    blockedBy(first: 50) { totalCount nodes { number state repository { nameWithOwner } } }
} } } } }"""


def gh(what: str, directory: Path, *arguments: str) -> str:
    """What `gh` prints. `what` completes "cannot read …" when it fails."""
    try:
        run = subprocess.run(["gh", *arguments], cwd=directory, capture_output=True, text=True)
    except FileNotFoundError as error:
        raise Unreadable(f"cannot run gh ({error}). If it is not installed: `brew install gh`") from error
    if run.returncode != 0:
        raise Unreadable(f"cannot read {what} ({run.stderr.strip() or f'gh: exit {run.returncode}'})")
    return run.stdout


def repository(directory: Path) -> str:
    what = "which GitHub repository this is"
    return gh(what, directory, "repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner").strip()


def ask(what: str, directory: Path, repo: str, query: str, *options: str) -> Any:
    owner, name = repo.split("/")
    fields = (f"query={query}", f"owner={owner}", f"name={name}")
    answer = gh(what, directory, "api", "graphql", *options, *(f"--raw-field={x}" for x in fields))
    try:
        return json.loads(answer)
    except ValueError as error:
        raise Unreadable(f"cannot read {what}: GitHub's answer is not JSON ({error})") from error


def read_issue(directory: Path, repo: str, query: str, number: int) -> Issue:
    what = f"issue #{number} in {repo}"
    issue = ask(what, directory, repo, query, "-F", f"number={number}")["data"]["repository"]["issue"]
    if issue is None:
        raise Unreadable(f"cannot read {what}: there is none")
    return issue


def whole(answer: Any) -> bool:
    """Whether every list in an answer came back in full."""
    if isinstance(answer, list):
        return all(map(whole, answer))
    if not isinstance(answer, dict):
        return True
    return answer.get("totalCount", 0) == len(answer.get("nodes", [])) and all(map(whole, answer.values()))


def require_whole(issues: Iterable[Issue]) -> None:
    if cut := [f"#{x['number']}" for x in issues if not whole(x)]:
        raise Unreadable(f"more links or labels than this reads in one query: {', '.join(cut)}")


# What an issue says


def is_open(issue: Issue) -> bool:
    return issue["state"] == "OPEN"


def kind(issue: Issue) -> str | None:
    return (issue["issueType"] or {}).get("name")


def labeled(issue: Issue, label: str) -> bool:
    return any(x["name"] == label for x in issue["labels"]["nodes"])


def planned(feature: Issue, tasks: int) -> bool:
    """Whether the owner approved this open Feature's plan, and it has Tasks to build."""
    return is_open(feature) and labeled(feature, "ready") and tasks > 0


def open_blockers(issue: Issue) -> list[Issue]:
    return [x for x in issue["blockedBy"]["nodes"] if is_open(x)]


# How issues block each other


def links(issues: Iterable[Issue], repo: str, *, open_only: bool = False) -> Blockers:
    """The links among these issues, leaving out any to an issue that is not one of them. With
    `open_only`, those that still block: a closed issue no longer does."""
    by_number = {x["number"]: x for x in issues}
    return {
        number: [
            b["number"]
            for b in (open_blockers(issue) if open_only else issue["blockedBy"]["nodes"])
            if b["repository"]["nameWithOwner"] == repo and b["number"] in by_number
        ]
        for number, issue in by_number.items()
    }


def everything_above(blockers: Blockers) -> dict[int, set[int]]:
    """Every issue that blocks each one, directly or through others. One in a loop is above itself."""

    def above(number: int) -> set[int]:
        seen: set[int] = set()
        left = list(blockers[number])
        while left:
            if (blocker := left.pop()) not in seen:
                seen.add(blocker)
                left += blockers[blocker]
        return seen

    return {number: above(number) for number in blockers}


def shortest(blockers: Blockers, above: dict[int, set[int]], number: int) -> list[int]:
    """An issue's blockers, less each one that another of them waits on, unless they wait on each other."""
    direct = blockers[number]
    return [b for b in direct if not any(b in above[other] and other not in above[b] for other in direct)]


def in_loops(blockers: Blockers) -> list[int]:
    return sorted(number for number, above in everything_above(blockers).items() if number in above)


def blockers_first(blockers: Blockers) -> list[int]:
    """These numbers so that each follows what blocks it. They must hold no loop."""
    order = TopologicalSorter(blockers)
    order.prepare()
    done: list[int] = []
    while order:
        done += (free := sorted(order.get_ready()))
        order.done(*free)
    return done


def others(issue: Issue, repo: str, known: Iterable[int]) -> list[str]:
    """The open blockers of an issue that are not among those known, by name."""
    return [
        f"#{b['number']}" if home == repo else f"{home}#{b['number']}"
        for b in open_blockers(issue)
        if (home := b["repository"]["nameWithOwner"]) != repo or b["number"] not in known
    ]


def hashes(numbers: Iterable[int]) -> str:
    return ", ".join(f"#{n}" for n in numbers)


# check


def read_plans(directory: Path, repo: str, target: int) -> list[Issue]:
    """A Feature and the open Features it waits on, directly or through others."""
    plans: dict[int, Issue] = {}
    left = [target]
    for number in left:
        if number in plans:
            continue
        issue = plans[number] = read_issue(directory, repo, ONE_PLAN, number)
        if not whole(issue):
            raise Unreadable(
                f"#{number} has more links than this reads in one query, so its plan cannot be checked. "
                "Split the Feature"
            )
        left += [
            b["number"]
            for b in open_blockers(issue)
            if kind(b) == "Feature" and b["repository"]["nameWithOwner"] == repo
        ]
    return list(plans.values())


def broken_rules(features: list[Issue], repo: str) -> list[str]:
    """Each place where a plan could not be built on its own: only Features block Features, only
    siblings block Tasks, and nothing blocks in a loop. Closed issues no longer block, so they break
    no rule."""

    def abroad(blocker: Issue) -> bool:
        return blocker["repository"]["nameWithOwner"] != repo

    broken = [
        f"#{x['number']} is not a Feature. Plan the Feature it belongs to, or make it one."
        for x in features
        if kind(x) != "Feature"
    ]
    for feature in features:
        for b in open_blockers(feature):
            blocked = f"Feature #{feature['number']} is blocked by #{b['number']}"
            if abroad(b):
                home = b["repository"]["nameWithOwner"]
                broken.append(f"{blocked} in another repository, {home}, which this plan cannot order.")
            elif kind(b) != "Feature":
                broken.append(
                    f"{blocked}, which is not a Feature. Block it on the Feature that #{b['number']} belongs to, "
                    f"or make #{b['number']} one."
                )
    open_tasks = {x["number"]: [t for t in x["subIssues"]["nodes"] if is_open(t)] for x in features}
    broken += [
        f"#{task['number']} in Feature #{number} is blocked by #{b['number']}, which is not its sibling. Block one "
        "Feature on the other instead, or move a Task so that both are in the later one."
        for number, tasks in open_tasks.items()
        for task in tasks
        for b in open_blockers(task)
        if abroad(b) or (b["parent"] or {}).get("number") != number
    ]
    if loop := in_loops(links(features, repo, open_only=True)):
        broken.append(
            f"Features block each other in a loop: {hashes(loop)}. Move the Task that points backwards into the "
            "later Feature, or merge them."
        )
    broken += [
        f"Tasks in Feature #{number} block each other in a loop: {hashes(loop)}."
        for number, tasks in open_tasks.items()
        if (loop := in_loops(links(tasks, repo, open_only=True)))
    ]
    return broken


def check(directory: Path, number: int) -> int:
    repo = repository(directory)
    features = read_plans(directory, repo, number)
    if broken := broken_rules(features, repo):
        print("\n".join(broken), file=sys.stderr)
        return 1
    by_number = {x["number"]: x for x in features}
    for n in blockers_first(links(features, repo, open_only=True)):
        feature = by_number[n]
        ready = planned(feature, feature["subIssues"]["totalCount"])
        print(f"#{n} {'ready' if ready else 'not ready'}: {feature['title']}")
    return 0


# draw


def graph(features: list[Issue], repo: str) -> dict[str, Any]:
    """What the page draws: the open Features, and those that are done, which it can hide."""
    features = [x for x in features if kind(x) == "Feature"]
    require_whole(features)
    opened = sorted(filter(is_open, features), key=lambda x: x["number"])
    done = sorted((x for x in features if x["stateReason"] == "COMPLETED"), key=lambda x: x["number"])
    ready = {x["number"] for x in opened if planned(x, x["subIssuesSummary"]["total"])}
    now = links(opened, repo)
    now_above = everything_above(now)
    ever = links(opened + done, repo)
    ever_above = everything_above(ever)

    def common(x: Issue) -> dict[str, Any]:
        return {
            **{key: x[key] for key in ("number", "title", "url", "milestone")},
            "done": x["subIssuesSummary"]["completed"],
            "total": x["subIssuesSummary"]["total"],
            "byAll": shortest(ever, ever_above, x["number"]),
        }

    def drawn(x: Issue) -> dict[str, Any]:
        n = x["number"]
        state = "active" if x["subIssuesSummary"]["completed"] > 0 else "ready" if n in ready else "design"
        other = others(x, repo, now)
        return common(x) | {
            "loop": n in now_above[n],
            "by": shortest(now, now_above, n),
            "direct": now[n],
            "other": other,
            "state": state,
            "blocked": bool(open_blockers(x)),
            # A design can be planned while it is blocked, once every open Feature it waits on is planned.
            "plannable": state == "design" and now_above[n] <= ready and not other,
        }

    free = {"loop": False, "by": [], "direct": [], "other": [], "state": "done", "blocked": False, "plannable": False}
    return {
        "repo": repo,
        "at": f"{dt.datetime.now(dt.UTC):%Y-%m-%dT%H:%M:%SZ}",
        "features": [drawn(x) for x in opened],
        "done": [common(x) | free for x in done],
    }


def compact(data: Any) -> str:
    return json.dumps(data, ensure_ascii=False, separators=(",", ":"))


def page(directory: Path) -> str:
    """The graph as one HTML page, read from GitHub now."""
    repo = repository(directory)
    pages = ask(f"the issues of {repo}", directory, repo, EVERY_FEATURE, "--paginate", "--slurp")
    features = [x for answer in pages for x in answer["data"]["repository"]["issues"]["nodes"]]
    # The page holds the data in a script element, which `</` in a title could close.
    data = compact(graph(features, repo)).replace("<", "\\u003c")
    return Path(__file__).with_name("page.html").read_text(encoding="utf-8").replace("@DATA@", data, 1)


# details


def details(directory: Path, number: int) -> str:
    """A Feature's description and its Tasks, with how they block each other, as JSON."""
    repo = repository(directory)
    feature = read_issue(directory, repo, ONE_IN_DETAIL, number)
    if kind(feature) != "Feature":
        raise Unreadable(f"cannot show #{number}: it is not a Feature")
    tasks = feature["subIssues"]["nodes"]
    if feature["subIssues"]["totalCount"] != len(tasks):
        raise Unreadable(f"#{number} has more Tasks than this reads in one query")
    require_whole(tasks)
    if away := [f"{home}#{t['number']}" for t in tasks if (home := t["repository"]["nameWithOwner"]) != repo]:
        raise Unreadable(f"#{number} has Tasks in another repository: {', '.join(away)}")

    def dropped(task: Issue) -> bool:
        return task["state"] == "CLOSED" and task["stateReason"] != "COMPLETED"

    def state(task: Issue) -> str:
        if dropped(task):
            return "dropped"
        if not is_open(task):
            return "done"
        return "waiting" if open_blockers(task) else "next"

    # A Task closed without being done takes no part in the order of the rest.
    blockers = links([t for t in tasks if not dropped(t)], repo)
    above = everything_above(blockers)
    known = {t["number"] for t in tasks}
    shown = [
        {
            **{key: t[key] for key in ("number", "title", "url")},
            "body": t["bodyHTML"],
            "type": kind(t),
            "human": labeled(t, "human"),
            "by": [] if dropped(t) else shortest(blockers, above, t["number"]),
            "other": others(t, repo, known),
            "state": state(t),
        }
        for t in tasks
    ]
    return compact({"body": feature["bodyHTML"], "tasks": shown})


def issue_number(text: str) -> int:
    if not (text.isascii() and text.isdigit() and int(text)):
        raise argparse.ArgumentTypeError(f"'{text}' is not an issue number")
    return int(text)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check").add_argument("feature", type=issue_number)
    commands.add_parser("draw").add_argument("output", type=Path)
    commands.add_parser("details").add_argument("feature", type=issue_number)
    options = parser.parse_args()
    here = Path.cwd()
    try:
        match options.command:
            case "check":
                return check(here, options.feature)
            case "draw":
                drawn = page(here)
                try:
                    options.output.write_text(drawn, encoding="utf-8")
                except OSError as error:
                    raise Unreadable(f"cannot write {options.output} ({error.strerror})") from error
            case "details":
                print(details(here, options.feature))
    except Unreadable as error:
        print(f"features.py: {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
