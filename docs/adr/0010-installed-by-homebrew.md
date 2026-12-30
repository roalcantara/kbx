# 0010. Installed by Homebrew, which starts it at login

- Status: accepted
- Date: 2026-12-30

## Context

kbx is useful only while it runs: ⌥K must answer at any time. It was built and copied by hand (`mise run install`) and
started by hand, and it opened its panel at every start. Nothing stopped two copies from running.

## Decision

`Formula/kbx.rb`, in this repository, installs the released `kbx.app` and declares its login service. `brew bundle`
installs, starts and updates kbx from two Brewfile lines.

- **A formula, not a cask:** a cask cannot declare a service, and its download is quarantined, which macOS refuses for an
  app signed ad hoc.
- **Not `cargo install`:** it compiles the whole UI on each machine, and gives neither an app bundle nor a service.
- **In this repository, not a `homebrew-*` one:** the release commit sets `url` and `sha256` itself
  (`mise run release:formula`), with no second repository and no token for it. The tap needs its URL.
- **The service** runs `kbx --background`, which keeps the panel hidden, and starts it again only when it fails: ⌘Q
  quits it until the next login.
- **One instance** (`crates/kbx-app/src/instance.rs`): the first holds a lock in the data folder; a later start connects
  to its socket, which shows the panel, and ends. The system frees the lock after a crash.

## Consequences

- A hidden kbx that cannot register ⌥K opens its panel to say so: nothing else could.
- `mise run app` and `mise run show` stop the installed kbx first, or they would only show it.
- For a moment in each release the formula names a file that is not uploaded yet.
- `brew upgrade` alone does not restart kbx; `brew bundle` does, through `restart_service: :changed`.
