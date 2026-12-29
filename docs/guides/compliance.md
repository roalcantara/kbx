# Compliance

The checklists kbx is held to, each item with its evidence; an unchecked item says why and what would close it. Sources:
the GPUI Kit Coding Guides ("Implementation checklist", "Theme and styling", "Events, actions, and focus", "Performance
rules"), the GPUI Kit Design Guides ("Accessibility checklist", "Interface language"), and the rust-best-practices quick
reference. Files are in `crates/kbx-app/src/`, tests in `crates/kbx-app/tests/shortcuts.rs`, unless said otherwise.

## GPUI Kit coding guides

- [x] State and side-effect ownership are explicit: `ShortcutsView` owns the snapshot, the plan, the outline, the query,
      the filter and the panes; each source is read on the background executor and reports by itself
      (`shortcuts_view.rs`, `one_refresh_at_a_time`).
- [x] `RenderOnce` versus `Entity<T>` is deliberate: the view with state and focus is an entity; headings, rows, icons and
      caps are stateless elements (`ui/`).
- [x] Theme tokens replace visual literals: colours come from the active theme (`theme::scheme`), sizes and type roles
      from DESIGN.md's front matter (`ui::design`); the ast-grep rule `no-literal-design` keeps literals out of views.
- [x] Keyboard actions, focus and overlays work together: every action has a binding in a context (`keys::key_bindings`);
      the search keeps the keyboard; Esc closes the move, the panel, then the details, before the panel hides
      (`escape_cancels_before_anything_else`, `escape_closes_details_then_hides_kbx`).
- [x] Loading, empty and error paths are represented: reading, no match, nothing planned and every source failed each have
      an empty view (`says_why_the_list_is_empty`); a failed source keeps its last shortcuts and is named in the footer
      (`a_failed_source_keeps_its_rows`); a plan that cannot be saved, a bad setting and a taken hotkey become notices.
- [x] Public API additions preserve direction and encapsulation: `kbx-domain` has no UI dependency (hk `domain-purity`);
      `kbx-app` exposes only what `main` and its UI tests use (`lib.rs`).
- [x] Tests prove behaviour at the right layer: the engine's units in `kbx-domain`; UI tests that press keys in a window.
- [x] The app is always dark (D1): a deliberate departure from GPUI Kit's appearance guidance.
- [x] Slow work never blocks typing: a source has 10 s and is then stopped (`kbx_domain::scan`), and the last snapshot is
      shown meanwhile (`shows_the_cache_before_any_source_answers`).

## GPUI Kit design guides

- [x] Every action is reachable by keyboard: each has keys, or a row in ⌘K (`the_actions_act_on_the_list`).
- [x] Focus follows the task: the move pane takes the keyboard while it is open, and the search gets it back.
- [x] Status is not told by colour alone: each has its own icon and a tooltip with its name and meaning
      (`ui/status_icon.rs`).
- [x] Copy follows Raycast's Title Case, with an ellipsis only on commands that ask for more ("Move…", "Theme…"): an
      owner-approved deviation from the GPUI Kit Design Guides ([DESIGN.md](../../DESIGN.md)). Messages stay sentences.
- [x] Errors read as what happened and what to do: "Couldn’t register ⌥K: … Another app may be using it."
- [x] An app-level Quit command exists: ⌘Q, and _Quit_ in ⌘K (`quit_asks_the_app_to_quit`).
- [ ] Assistive technology hears a row's keys and statuses. A row's accessibility label is its name only, and a heading's
      its app only (`ui/shortcut_row.rs`, `ui/app_heading.rs`): add the keys and the status names to both labels.
- [ ] Checked with VoiceOver. The knowledge base's list was; the shortcuts list was not yet, and the test platform builds
      no accessibility tree.

## Rust best practices

- [x] Fallible operations return `Result`; no `unwrap` or `expect` outside tests (`clippy::unwrap_used` and
      `expect_used` are denied by the gate, `clippy.toml` allows them only in tests).
- [x] `thiserror` for every error type (`ScanError`, `ConfigError`, `PanelError`); no `anyhow`.
- [x] `#[expect(lint, reason = …)]` instead of `#[allow]`: no `allow` attribute remains in the crates.
- [x] Clippy `pedantic` with `-D warnings` on all targets, in the gate (`mise run gate`).
- [x] Public items are documented: `missing_docs` on both library crates, an error under the gate's `-D warnings`.
- [x] A doc test shows the engine's public API (`crates/kbx-domain/src/lib.rs`); the gate runs it.
- [x] Tests are named for the behaviour they prove (`a_move_survives_a_restart`).
- [x] The release build uses LTO (`profile.release`).
- [x] No `TODO` without an issue: none in the crates.
- [x] No unsafe code: `unsafe_code = "forbid"` for the workspace.

## Repository conventions

- [x] Tool versions pinned in `mise.toml`, including the packager and the line counter.
- [x] Dependencies audited by `cargo deny`; exceptions recorded with reasons (ADR 0005).
- [x] The release binary stays within its size budget (`tools/size/budget`, `mise run size`).
- [x] A signed, installable `.app` is built by one task (`mise run package`); the bundle id is shared with the app
      identity (`kbx_app::APP_ID`).
