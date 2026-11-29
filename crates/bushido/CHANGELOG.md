# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0](https://github.com/efg907/bushido/releases/tag/v0.1.0) - 2026-11-29

### Added

- install just and prek, and fail loudly without just
- codify Conventional Commits in bushido
- one `bushido update` for template drift, projects and upgrades
- port the hooks and installer to one Rust binary ([#1](https://github.com/efg907/bushido/pull/1))
- bushido v2, principles, hooks and skills for Claude Code

### Other

- refuse fixup commits in a pull request
- merge by rebase and check each commit that lands
- make bushido its own first bushido project
