# 0003. Render mermaid natively

- Status: superseded by [ADR 0009](0009-kbx-is-the-shortcuts-app.md); deferred before (design decision D8, 2026-10-09)
- Date: 2026-10-08

## Context

kbx's notes Markdown turns a `mermaid` notes block into an image served by `mermaid.ink`: it needs the network
and sends the diagram source to a third party.

## Decision

The Markdown stays as it is, byte for byte. `kbx-app` renders those image references, when
they point at `mermaid.ink`, with the `merman` crate instead, offline.

## Consequences

Diagrams render offline and privately. `merman` adds to the binary; its size is reported separately.

## Update, 2026-10-09

Deferred out of the MVP by the owner (D8). `kbx-app` shows the `mermaid.ink` image the Markdown links, as Raycast
does; `merman` is the first follow-up after the MVP.
