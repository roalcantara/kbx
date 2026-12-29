# 0005. Pin GPUI Kit and what it brings

- Status: accepted
- Date: 2026-10-09; updated 2026-12-29 for GPUI Kit 1.2.0

## Context

`kbx-app` depends on GPUI Kit alone (ADR 0001), and through it on GPUI's text, platform and HTTP stacks. Three
things follow from that tree and need a decision rather than a workaround.

## Decision

- `gpui-kit` is pinned to `=1.2.0`. An upgrade is its own change, re-running every gate.
- Its tree-sitter grammars are enabled for the fence languages the corpus uses: bash (also `sh`, `zsh`),
  javascript, typescript, python, ruby, yaml, sql, toml, markdown, kotlin. JSON and plain text are built in. Any
  other fence renders unhighlighted.
- `tree-sitter-sequel` is held at `0.3.11` in `Cargo.lock`: 0.3.13's SQL parse table is 13 MB where
  0.3.11's is 2.4 MB, and the binary has a budget. `cargo update -p tree-sitter-sequel --precise 0.3.11` restores it after a
  `cargo update`. It also asks for `cc ~1.2`, which holds `cc` at `1.2.67`.
- `deny.toml` allows two more permissive licenses in the tree (0BSD, BSL-1.0). It ignores no advisory: the
  unmaintained crates that 0.7.1 pulled in are gone from 1.2.0's tree. Both are reviewed again on every upgrade.
- The release binary has a size budget, `tools/size/budget`: the first release build on GPUI Kit 1.2.0 (34,240,368 bytes)
  plus 5 %; it was 0.7.1's 29,184,624 plus 5 % until then.
  The `size-budget` hk step fails above it; raising it is an owner decision.

## Consequences

The app is reproducible from the lockfile. Its supply-chain exceptions are visible in one place, with reasons,
instead of being silenced.
