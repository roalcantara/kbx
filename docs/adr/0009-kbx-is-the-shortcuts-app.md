# 0009. kbx is the shortcuts app

- Status: accepted
- Date: 2026-12-29
- Supersedes: [ADR 0002](0002-sqlite-schema-parity.md), [ADR 0003](0003-native-mermaid.md), and the adoption path of
  [ADR 0008](0008-kbx-stays-its-own-code.md)

## Context

kbx searched a personal knowledge base. The owner moved that knowledge base to Raycast for good: keeping it in two apps
cost too much.

A need nothing covers is to see, search and reorganise every keyboard shortcut on the Mac. Raycast's own Hotkeys screen
shows a few rows. Keyclash reads macOS and the apps, but not zsh or neovim, and does not know which shortcuts can be
active together.

## Decision

- kbx becomes the shortcuts app and does only that. The knowledge base is removed, not hidden: entries, YAML sources,
  Skills, notes, SQLite and their screens. Its last version is the local git tag `knowledge-base`.
- kbx keeps what the new job needs: the panel and its hotkey, the action panel, keycaps, themes, packaging and gates.
- Shortcuts come from five sources, each read on its own. Keyclash does the wide reading; kbx adds the owner's files,
  judges clashes by context itself, and ignores Keyclash's own list of conflicts.
- kbx plans moves and never applies them.

## Rejected

- **A new, small Rust app:** ends close to this one, after rebuilding packaging, checks and releases.
- **A native Swift app:** the least upkeep over the years, but nothing carries over.
- **Both in one app:** two purposes to keep up, one of them unused.
- **kbx applying the changes:** every app keeps its shortcuts in its own way, and a wrong write breaks the owner's
  settings.

## Consequences

- ADR 0008 still holds where it says that kbx stays its own code, on Rust and GPUI Kit. Its importers and bundled
  content are dropped.
- This is a breaking change: `--sync`, the entry types and the old settings are gone. An old setting in `config.toml` is
  ignored with a notice. `kbx.db` is no longer read, and can be deleted.
- SQLite, fmt-rs, the tree-sitter grammars and the patched macOS layer leave the build.
- kbx depends on Keyclash for macOS and most apps. Without it the other sources still load, and the footer says so.
