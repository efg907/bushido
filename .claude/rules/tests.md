---
paths:
  - "**/tests/**"
  - "**/tests.rs"
  - "**/*_test.*"
  - "**/*.test.*"
---

# Tests

- Test observable behavior through public interfaces. Never assert on private state.
- One behavior per test, and the name states it: `rejects_expired_token`, not `test_auth_3`.
- Deterministic: no wall clock, randomness, or network without an injected seam. Wait on an event, never a sleep; a sleep that only paces input or proves nothing happens in a span is fine.
- Property-test parsers, serializers, and anything with an inverse.
- A bug fix starts with a failing test that reproduces it.
- A failing test is a specification. Change it only when the specification changed, and say so in the commit message.
