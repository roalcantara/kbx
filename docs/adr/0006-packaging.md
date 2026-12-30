# 0006. Packaged as a `.app` by cargo-packager

- Status: accepted; installed by Homebrew since [ADR 0010](0010-installed-by-homebrew.md)
- Date: 2026-10-09

## Context

A binary started from a terminal is not a shippable Mac app: it has no bundle id, icon or `LSUIElement`, so it shows
in the Dock while the panel runs, and it cannot be added to Login Items, signed as an app or notarized.

## Decision

`cargo-packager` (pinned in `mise.toml`) builds `target/packager/kbx.app` from `[package.metadata.packager]` in
`crates/kbx-app/Cargo.toml`: bundle id `dev.roalcantara.kbx` (also `kbx_app::APP_ID`, GPUI's app identity),
`background-app = true` for `LSUIElement`, macOS 13 at least, and `assets/icon.icns`. `mise run package` signs it ad
hoc. The icon is drawn by `tools/icon/icon.swift` and converted by
`tools/icon/icns.sh`, so it can be regenerated.

Writing the `Info.plist` and the bundle layout by hand was the alternative; the packager does both, and also builds
DMGs when distribution needs one.

## Consequences

- An ad hoc signature runs only on the machine that made it. Distribution needs a Developer ID, the hardened runtime
  and notarization; the README lists the commands. Not done for the MVP.
- The packager runs `cargo build --release --locked -p kbx-app` itself, so the `.app` holds exactly the binary the size
  budget checks.
