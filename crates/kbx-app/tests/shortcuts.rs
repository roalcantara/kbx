//! UI integration tests: the production `ShortcutsView` in a headless window over a cache
//! built from the sample fixtures, driven by real key events.

#![expect(clippy::unwrap_used, reason = "a fixture that cannot be built is a failed test")]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use futures::FutureExt as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Context, Entity, Point, TestAppContext, Window, WindowBounds,
    WindowOptions, point, px, size,
};
use kbx_app::catalog::Catalog;
use kbx_app::config::Config;
use kbx_app::keys::key_bindings;
use kbx_app::mac::RunningApp;
use kbx_app::shortcuts_view::{DEBOUNCE, Pane, Seen, ShortcutsView};
use kbx_domain::board::Status;
use kbx_domain::keys::Keys;
use kbx_domain::outline::{Filter, Line, Presence};
use kbx_domain::plan::Plan;
use kbx_domain::read;
use kbx_domain::scan::Snapshot;
use kbx_domain::shortcut::{Shortcut, Source};

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../kbx-domain/tests/fixtures/shortcuts")
        .canonicalize()
        .unwrap()
}

fn fixture_sources() -> BTreeMap<Source, Vec<Shortcut>> {
    let dir = fixtures_dir();
    let hotkeys_path = dir.join("hotkeys.json");
    let notes_path = dir.join("shortcuts.yaml");
    BTreeMap::from([
        (
            Source::Keyclash,
            read::keyclash::read(&fs::read_to_string(dir.join("keyclash.json")).unwrap())
                .unwrap()
                .shortcuts,
        ),
        (
            Source::FnLayer,
            read::hotkeys::read(&fs::read_to_string(&hotkeys_path).unwrap(), &hotkeys_path)
                .unwrap()
                .shortcuts,
        ),
        (
            Source::Ghostty,
            read::ghostty::read(&fs::read_to_string(dir.join("ghostty.txt")).unwrap()).shortcuts,
        ),
        (
            Source::Neovim,
            read::neovim::read(&fs::read_to_string(dir.join("neovim.json")).unwrap())
                .unwrap()
                .shortcuts,
        ),
        (
            Source::Notes,
            read::notes::read(&fs::read_to_string(&notes_path).unwrap(), &notes_path)
                .unwrap()
                .shortcuts,
        ),
    ])
}

fn cached_config(home: &Path, with_cache: bool) -> Config {
    let config = Config::load(home, &home.join("data")).unwrap();
    if with_cache {
        Snapshot {
            scanned_at: Some(SystemTime::now()),
            sources: fixture_sources(),
        }
        .save(&config.cache_file())
        .unwrap();
    }
    config
}

fn ghostty_seen() -> Seen {
    let app = |name: &str, bundle: &str| RunningApp {
        name: name.to_string(),
        bundle: Some(bundle.to_string()),
    };
    Seen {
        front: Some(app("Ghostty", "com.mitchellh.ghostty")),
        running: vec![
            app("Ghostty", "com.mitchellh.ghostty"),
            app("Finder", "com.apple.finder"),
            app("Notes", "com.apple.Notes"),
        ],
    }
}

fn launch_with(cx: &mut TestAppContext, config: Config) -> (AnyWindowHandle, Entity<ShortcutsView>) {
    let seen = ghostty_seen();
    let catalog = Catalog::default();
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.bind_keys(key_bindings(&catalog, cx));
    });
    let bounds = Bounds::new(Point::default(), size(px(860.), px(520.)));
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..Default::default()
    };
    let task = cx.update(|cx| {
        gpui_kit::open_window(opts, cx, |window, cx| {
            cx.new(|cx| ShortcutsView::new(config, catalog, seen, window, cx))
        })
    });
    cx.run_until_parked();
    task.now_or_never().unwrap().unwrap()
}

fn launch_cached(cx: &mut TestAppContext) -> (tempfile::TempDir, AnyWindowHandle, Entity<ShortcutsView>) {
    let dir = tempfile::tempdir().unwrap();
    let config = cached_config(dir.path(), true);
    let (window, view) = launch_with(cx, config);
    (dir, window, view)
}

fn draw(window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
}

fn send_key(window: AnyWindowHandle, key: &'static str, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press(key, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn enter_query(window: AnyWindowHandle, text: &'static str, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input(text, cx);
    })
    .unwrap();
    cx.executor().advance_clock(DEBOUNCE + Duration::from_millis(20));
    cx.run_until_parked();
}

fn update_view(
    window: AnyWindowHandle,
    view: &Entity<ShortcutsView>,
    cx: &mut TestAppContext,
    f: impl FnOnce(&mut ShortcutsView, &mut Window, &mut Context<ShortcutsView>),
) {
    cx.update(|cx| {
        let _ = window.update(cx, |_, window, cx| view.update(cx, |v, cx| f(v, window, cx)));
    });
}

fn selected_line(view: &Entity<ShortcutsView>, cx: &mut TestAppContext) -> Option<Line> {
    cx.read(|cx| {
        let v = view.read(cx);
        v.selected().and_then(|ix| v.outline().lines.get(ix).cloned())
    })
}

fn app_states(view: &Entity<ShortcutsView>, cx: &mut TestAppContext) -> Vec<(String, Presence, bool)> {
    cx.read(|cx| {
        view.read(cx)
            .outline()
            .lines
            .iter()
            .filter_map(|line| match line {
                Line::App(a) => Some((a.app.clone(), a.presence, a.collapsed)),
                _ => None,
            })
            .collect()
    })
}

fn has_shortcuts(view: &Entity<ShortcutsView>, cx: &mut TestAppContext) -> bool {
    cx.read(|cx| {
        view.read(cx)
            .outline()
            .lines
            .iter()
            .any(|l| matches!(l, Line::Shortcut(_)))
    })
}

fn assert_selected_collapsed_app(view: &Entity<ShortcutsView>, app: &str, cx: &mut TestAppContext) {
    assert!(matches!(selected_line(view, cx), Some(Line::App(a)) if a.app == app && a.collapsed));
}

fn assert_selected_shortcut_expanded(view: &Entity<ShortcutsView>, cx: &mut TestAppContext) {
    assert!(matches!(selected_line(view, cx), Some(Line::Shortcut(_))));
    assert!(!app_states(view, cx)[0].2);
}

fn assert_every_app_collapsed(view: &Entity<ShortcutsView>, collapsed: bool, cx: &mut TestAppContext) {
    assert_eq!(has_shortcuts(view, cx), !collapsed);
    assert!(app_states(view, cx).iter().all(|(_, _, c)| *c == collapsed));
}

fn assert_toggle_all_apps(window: AnyWindowHandle, view: &Entity<ShortcutsView>, cx: &mut TestAppContext) {
    send_key(window, "shift-cmd-.", cx);
    assert_every_app_collapsed(view, true, cx);
    send_key(window, "shift-cmd-.", cx);
    assert_every_app_collapsed(view, false, cx);
}

#[gpui_kit::test]
fn lists_the_front_app_first(cx: &mut TestAppContext) {
    let (_dir, _window, view) = launch_cached(cx);
    let apps = app_states(&view, cx);
    assert_eq!((apps[0].0.as_str(), apps[0].1), ("Ghostty", Presence::InFront));
    let non_active = apps
        .iter()
        .position(|(_, p, _)| *p != Presence::InFront && *p != Presence::ActiveNow)
        .unwrap();
    assert!(non_active > 1, "active-now apps should follow Ghostty: {apps:?}");
    cx.read(|cx| {
        let v = view.read(cx);
        assert!(v.selected().is_some());
        assert!(v.status_text().starts_with("Ready"));
        assert!(v.status_text().contains("results"));
    });
}

#[gpui_kit::test]
fn typing_filters(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    enter_query(window, "cmd shift", cx);

    cx.read(|cx| {
        let lines = &view.read(cx).outline().lines;
        assert!(
            matches!(lines.first(), Some(Line::FreeHeading { app }) if app == "Ghostty"),
            "expected Free Keys heading for Ghostty first, got {:?}",
            lines.first()
        );
        assert!(matches!(lines.get(1), Some(Line::Free(keys)) if !keys.is_empty()));
    });
}

#[gpui_kit::test]
fn arrows_reach_a_collapsed_heading_and_enter_opens_it(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);

    send_key(window, "cmd-.", cx);
    assert_selected_collapsed_app(&view, "Ghostty", cx);

    let rebuilds_before = cx.read(|cx| view.read(cx).rebuild_count());
    send_key(window, "down", cx);
    send_key(window, "up", cx);
    assert_eq!(
        cx.read(|cx| view.read(cx).rebuild_count()),
        rebuilds_before,
        "moving selection must not rebuild the outline"
    );
    assert_selected_collapsed_app(&view, "Ghostty", cx);

    send_key(window, "enter", cx);
    assert_selected_shortcut_expanded(&view, cx);
}

#[gpui_kit::test]
fn cmd_dot_collapses_with_the_search_focused(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);

    send_key(window, "cmd-.", cx);
    assert_selected_collapsed_app(&view, "Ghostty", cx);

    send_key(window, "cmd-.", cx);
    assert_selected_shortcut_expanded(&view, cx);
}

#[gpui_kit::test]
fn shift_cmd_dot_collapses_all_then_expands_all(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    assert_toggle_all_apps(window, &view, cx);
}

#[gpui_kit::test]
fn a_click_toggles_a_heading(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    for expected in [true, false] {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click("heading-Ghostty", cx);
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(app_states(&view, cx)[0].2, expected);
    }
}

#[gpui_kit::test]
fn a_new_search_opens_the_matches(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    send_key(window, "shift-cmd-.", cx);
    enter_query(window, "redo", cx);

    let apps = app_states(&view, cx);
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].0, "neovim");
    assert!(!apps[0].2, "matching app must open on new search");
}

#[gpui_kit::test]
fn collapse_all_works_on_results(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    enter_query(window, "ctrl r", cx);
    assert_toggle_all_apps(window, &view, cx);
}

#[gpui_kit::test]
fn the_heading_sticks(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    draw(window, cx);
    assert_eq!(cx.read(|cx| view.read(cx).sticky()), None);

    cx.read(|cx| {
        view.read(cx).scroll_handle().set_offset(point(px(0.), px(-80.)));
    });
    draw(window, cx);
    assert_eq!(cx.read(|cx| view.read(cx).sticky()), Some(0));
}

#[gpui_kit::test]
fn page_and_end_keys_move(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    draw(window, cx);
    let first = cx.read(|cx| view.read(cx).selected().unwrap());
    let rebuilds = cx.read(|cx| view.read(cx).rebuild_count());

    send_key(window, "pagedown", cx);
    let after_pgdn = cx.read(|cx| view.read(cx).selected().unwrap());
    assert!(after_pgdn > first, "pagedown should advance: {first} -> {after_pgdn}");

    send_key(window, "pageup", cx);
    assert_eq!(cx.read(|cx| view.read(cx).selected().unwrap()), first);

    send_key(window, "cmd-down", cx);
    let last = cx.read(|cx| view.read(cx).selected().unwrap());
    assert!(last > after_pgdn);

    send_key(window, "cmd-up", cx);
    assert_eq!(cx.read(|cx| view.read(cx).selected().unwrap()), first);
    assert_eq!(cx.read(|cx| view.read(cx).rebuild_count()), rebuilds);
}

#[gpui_kit::test]
fn escape_closes_details_without_clearing_search(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    enter_query(window, "redo", cx);
    send_key(window, "enter", cx);
    assert_eq!(cx.read(|cx| view.read(cx).pane()), Pane::Details);

    send_key(window, "escape", cx);
    cx.read(|cx| {
        let v = view.read(cx);
        assert_eq!(v.pane(), Pane::None);
        assert_eq!(v.query_text(), "redo", "Esc must not clear the search");
    });

    send_key(window, "cmd-backspace", cx);
    cx.executor().advance_clock(DEBOUNCE + Duration::from_millis(20));
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| view.read(cx).query_text().to_string()), "");
}

#[gpui_kit::test]
fn says_why_the_list_is_empty(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let empty_config = cached_config(dir.path(), false);
    let (window, view) = launch_with(cx, empty_config);

    update_view(window, &view, cx, |v, _, cx| {
        v.set_loading_state_for_test(true, BTreeSet::new(), cx);
    });
    assert_eq!(
        cx.read(|cx| view.read(cx).empty_state()),
        Some(("Reading shortcuts…".to_string(), String::new()))
    );

    let all_failed: BTreeSet<Source> = Source::ALL.into_iter().collect();
    update_view(window, &view, cx, |v, _, cx| {
        v.set_loading_state_for_test(false, all_failed, cx);
    });
    assert_eq!(
        cx.read(|cx| view.read(cx).empty_state()),
        Some((
            "No shortcuts found".to_string(),
            "Every source failed. Press ⌘R to try again.".to_string()
        ))
    );

    let (_dir2, window2, view2) = launch_cached(cx);
    enter_query(window2, "zzzz-no-such-shortcut", cx);
    assert_eq!(
        cx.read(|cx| view2.read(cx).empty_state()),
        Some(("No shortcuts match".to_string(), String::new()))
    );

    update_view(window2, &view2, cx, |v, window, cx| {
        v.set_filter(Filter::Status(Status::Planned), window, cx);
    });
    assert_eq!(
        cx.read(|cx| view2.read(cx).empty_state()),
        Some((
            "Nothing planned yet".to_string(),
            "Select a shortcut and press ⌘E to move it.".to_string()
        ))
    );
}

#[gpui_kit::test]
fn the_footer_shows_each_states_keys(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let config = cached_config(dir.path(), true);
    let ghostty_rows = fixture_sources().remove(&Source::Ghostty).unwrap();
    let mut plan = Plan::default();
    plan.set(&ghostty_rows[0], Keys::parse("ctrl+opt+g").unwrap());
    plan.save(&config.plan_file()).unwrap();

    let (window, view) = launch_with(cx, config);

    assert_eq!(
        cx.read(|cx| view.read(cx).footer_keys()),
        ["Details ↵", "Move… ⌘E", "Collapse ⌘.", "Actions ⌘K"]
    );

    send_key(window, "cmd-.", cx);
    assert_eq!(
        cx.read(|cx| view.read(cx).footer_keys()),
        ["Expand ↵", "Expand All ⇧⌘."]
    );

    send_key(window, "cmd-.", cx);
    update_view(window, &view, cx, |v, window, cx| {
        v.set_filter(Filter::Status(Status::Planned), window, cx);
    });
    assert_eq!(
        cx.read(|cx| view.read(cx).footer_keys()),
        ["Details ↵", "Copy Change List ⌘↵", "Remove ⌘⌫"]
    );

    update_view(window, &view, cx, |v, window, cx| {
        v.set_filter(Filter::All, window, cx);
        v.set_pane_for_test(Pane::Move, None, cx);
    });
    assert_eq!(cx.read(|cx| view.read(cx).footer_keys()), ["Cancel esc"]);

    update_view(window, &view, cx, |v, _, cx| {
        v.set_pane_for_test(Pane::Move, Some(Keys::parse("ctrl+opt+g").unwrap()), cx);
    });
    assert_eq!(
        cx.read(|cx| view.read(cx).footer_keys()),
        ["Add to Plan ↵", "Cancel esc"]
    );
}
