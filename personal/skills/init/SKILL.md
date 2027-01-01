---
name: init
description: "Set up bushido in a project: a `just check` gate, then on GitHub a protected main branch that takes only squash-merged pull requests with Conventional Commit titles, passing checks, and linear, signed history."
disable-model-invocation: true
---

## 1. Give the project its gate

Follow `/bushido-core:init`. If the project already has everything it sets up, say so and go on.

## 2. Protect the main branch

If the repository is on GitHub (`gh repo view`), set up how changes land. Show the owner what changes and do it on their yes, since it changes the repository's settings for everyone. CI must run `just check`; if it does not, propose the workflow first.

- Copy `${CLAUDE_SKILL_DIR}/github/pr-title.yml` to `.github/workflows/` and `${CLAUDE_SKILL_DIR}/github/committed.toml` to the root. Add the committed hook below to the prek config. It checks only the pull request title, in CI: branch commits are folded away by the squash.
- Land that on a branch through a pull request, so CI and the title check have run once: a required check that has never run blocks every merge.
- Then run `${CLAUDE_SKILL_DIR}/github/protect.sh <owner>/<repo> <each CI check, as its run names it> title`. Read the names from `gh pr checks`. It turns on the GitHub ruleset in `ruleset.json` (no direct pushes or force pushes, a pull request with passing checks, linear history, signed commits, squash only) and sets the squash commit to the pull request's title and body.
- GitHub signs the squash commit, but its signed-commits rule also checks the branch's own commits: an unsigned one blocks the merge. Before turning the ruleset on, check that `git log --show-signature -1` shows a good signature and that GitHub reports the last pushed commit as verified (`gh api repos/<owner>/<repo>/commits/<sha> --jq .commit.verification.verified`). If not, the owner sets up signing: a key registered on their GitHub account as a signing key, then `git config --global gpg.format ssh`, `user.signingkey` and `commit.gpgsign true`. That is theirs to do.

```yaml
  - repo: https://github.com/crate-ci/committed
    rev: 02af07ed1d11ad69a96ab75f08c9831a4e2c00da # frozen: v1.1.12
    hooks:
      - id: committed
        alias: committed-title
        name: committed (pull request title)
        args: [--commit-file]
        stages: [manual]
```
