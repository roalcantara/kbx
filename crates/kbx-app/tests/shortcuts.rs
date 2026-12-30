//! UI integration tests: the production `ShortcutsView` in a headless window over a cache
//! built from the sample fixtures, driven by real key events.

#![expect(clippy::unwrap_used, reason = "a fixture that cannot be built is a failed test")]

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};
use std::{fs, thread};

use futures::FutureExt as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, Entity, Point, TestAppContext, Window, WindowBounds,
    WindowOptions, point, px, size,
};
use kbx_app::APP_ID;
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
use kbx_domain::scan::{ScanError, Snapshot};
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

fn write_script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn write_sources_config(home: &Path, keyclash: &Path, ghostty: &Path, nvim: &Path, hotkeys: &Path, notes: &Path) {
    let prefs = home.join(".config/kbx/config.toml");
    fs::create_dir_all(prefs.parent().unwrap()).unwrap();
    fs::write(
        prefs,
        format!(
            "keyclash_command = \"{}\"\nghostty_command = \"{}\"\nnvim_command = \"{}\"\nhotkeys_path = \"{}\"\nnotes_path = \"{}\"\n",
            keyclash.display(),
            ghostty.display(),
            nvim.display(),
            hotkeys.display(),
            notes.display(),
        ),
    )
    .unwrap();
}

/// Shell for a source that waits until [`answer`], or until the test and its folder are gone.
fn held(home: &Path) -> String {
    let home = home.display();
    format!("while [ -d \"{home}\" ] && [ ! -e \"{home}/answer\" ]; do sleep 0.02; done\n")
}

/// Lets the held sources of `home` answer.
fn answer(home: &Path) {
    fs::write(home.join("answer"), "").unwrap();
}

fn fixture_script_config(home: &Path, with_cache: bool, is_held: bool, count_file: Option<&Path>) -> Config {
    let dir = fixtures_dir();
    let bin = home.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let delay = if is_held { held(home) } else { String::new() };
    let count = count_file.map_or_else(String::new, |p| format!("echo x >> \"{}\"\n", p.display()));

    let keyclash = bin.join("keyclash");
    write_script(
        &keyclash,
        &format!("{count}{delay}cat \"{}\"", dir.join("keyclash.json").display()),
    );
    let ghostty = bin.join("ghostty");
    write_script(
        &ghostty,
        &format!("{delay}cat \"{}\"", dir.join("ghostty.txt").display()),
    );
    let nvim = bin.join("nvim");
    write_script(
        &nvim,
        &format!("{delay}cp \"{}\" \"$KBX_OUT\"", dir.join("neovim.json").display()),
    );

    write_sources_config(
        home,
        &keyclash,
        &ghostty,
        &nvim,
        &dir.join("hotkeys.json"),
        &dir.join("shortcuts.yaml"),
    );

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

fn cached_config(home: &Path, with_cache: bool) -> Config {
    fixture_script_config(home, with_cache, false, None)
}

fn wait_refresh_done(view: &Entity<ShortcutsView>, cx: &mut TestAppContext) {
    for _ in 0..2000 {
        cx.run_until_parked();
        if !cx.read(|cx| view.read(cx).is_refreshing()) {
            return;
        }
        thread::sleep(Duration::from_millis(5));
    }
    panic!("refresh did not finish within 10 s");
}

fn collapse_second_app_and_pick_second_row(
    window: AnyWindowHandle,
    view: &Entity<ShortcutsView>,
    cx: &mut TestAppContext,
) -> String {
    let second_app = app_states(view, cx)[1].0.clone();
    update_view(window, view, cx, |v, window, cx| {
        v.toggle_app_for_test(&second_app, window, cx);
    });
    send_key(window, "cmd-up", cx);
    send_key(window, "down", cx);
    second_app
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
    cx.executor().allow_parking();
    let seen = ghostty_seen();
    let (catalog, _) = Catalog::load(config.overrides());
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
    wait_refresh_done(&view, cx);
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

/// As [`launch_cached`], with `overrides` of the catalog in config.toml.
fn launch_overriding(
    overrides: &str,
    cx: &mut TestAppContext,
) -> (tempfile::TempDir, AnyWindowHandle, Entity<ShortcutsView>) {
    let dir = tempfile::tempdir().unwrap();
    cached_config(dir.path(), true);
    let prefs = dir.path().join(".config/kbx/config.toml");
    let sources = fs::read_to_string(&prefs).unwrap();
    fs::write(&prefs, format!("{sources}{overrides}")).unwrap();
    let (window, view) = launch_with(cx, Config::load(dir.path(), &dir.path().join("data")).unwrap());
    wait_refresh_done(&view, cx);
    (dir, window, view)
}

/// As [`launch_cached`], still refreshing: every Keyclash run adds a line to the file, held until [`answer`] if `is_held`.
fn launch_counting(
    cx: &mut TestAppContext,
    is_held: bool,
) -> (tempfile::TempDir, PathBuf, AnyWindowHandle, Entity<ShortcutsView>) {
    let dir = tempfile::tempdir().unwrap();
    let count_file = dir.path().join("keyclash.count");
    let config = fixture_script_config(dir.path(), true, is_held, Some(&count_file));
    let (window, view) = launch_with(cx, config);
    (dir, count_file, window, view)
}

/// As [`launch_cached`], with a saved plan that moves a Ghostty shortcut to ⌃⌥G; that shortcut comes last.
fn launch_planned(cx: &mut TestAppContext) -> (tempfile::TempDir, AnyWindowHandle, Entity<ShortcutsView>, Shortcut) {
    let dir = tempfile::tempdir().unwrap();
    let config = cached_config(dir.path(), true);
    let moved = fixture_sources().remove(&Source::Ghostty).unwrap().remove(0);
    let mut plan = Plan::default();
    plan.set(&moved, Keys::parse("ctrl+opt+g").unwrap());
    plan.save(&config.plan_file()).unwrap();
    let (window, view) = launch_with(cx, config);
    wait_refresh_done(&view, cx);
    (dir, window, view, moved)
}

/// ⌘P, `text`, ↵.
fn choose_filter(window: AnyWindowHandle, text: &'static str, cx: &mut TestAppContext) {
    send_key(window, "cmd-p", cx);
    enter_query(window, text, cx);
    send_key(window, "enter", cx);
}

/// Counts how often `set` is called back instead of the real thing.
fn count_calls(
    window: AnyWindowHandle,
    view: &Entity<ShortcutsView>,
    cx: &mut TestAppContext,
    set: impl FnOnce(&mut ShortcutsView, Box<dyn Fn(&mut App)>),
) -> Arc<AtomicUsize> {
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    update_view(window, view, cx, |v, _, _| {
        set(
            v,
            Box::new(move |_| {
                count.fetch_add(1, Ordering::Relaxed);
            }),
        );
    });
    calls
}

fn count_hides(window: AnyWindowHandle, view: &Entity<ShortcutsView>, cx: &mut TestAppContext) -> Arc<AtomicUsize> {
    count_calls(window, view, cx, ShortcutsView::set_on_hide)
}

fn count_quits(window: AnyWindowHandle, view: &Entity<ShortcutsView>, cx: &mut TestAppContext) -> Arc<AtomicUsize> {
    count_calls(window, view, cx, ShortcutsView::set_on_quit)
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
    send_key(window, "cmd-.", cx);
    assert_every_app_collapsed(view, true, cx);
    send_key(window, "cmd-.", cx);
    assert_every_app_collapsed(view, false, cx);
}

#[gpui_kit::test]
fn the_first_reading_ends_on_the_first_shortcut(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let config = fixture_script_config(dir.path(), false, true, None);
    let (window, view) = launch_with(cx, config);
    for source in [Source::FnLayer, Source::Keyclash, Source::Ghostty] {
        let rows = fixture_sources().remove(&source).unwrap();
        apply_source(window, &view, source, Ok(read_of(rows)), cx);
    }
    assert_eq!(app_states(&view, cx)[0].0, "Ghostty");
    assert_eq!(selected_shortcut(&view, cx).app, "Ghostty");

    // Once chosen, a row keeps the selection.
    send_key(window, "down", cx);
    let chosen = selected_shortcut(&view, cx);
    let mut rows = fixture_sources().remove(&Source::Ghostty).unwrap();
    let mut fresh = rows[0].clone();
    fresh.name = "AAA Fresh".to_owned();
    rows.insert(0, fresh);
    apply_source(window, &view, Source::Ghostty, Ok(read_of(rows)), cx);
    assert_eq!(selected_shortcut(&view, cx), chosen);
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

    send_key(window, "left", cx);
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
fn left_collapses_and_right_expands_the_app(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    send_key(window, "down", cx);
    let chosen = selected_shortcut(&view, cx);
    send_key(window, "right", cx);
    assert_eq!(selected_shortcut(&view, cx), chosen, "already expanded");

    for _ in 0..2 {
        send_key(window, "left", cx);
        assert_selected_collapsed_app(&view, "Ghostty", cx);
    }
    assert!(!app_states(&view, cx)[1].2, "only the selected app collapses");

    send_key(window, "right", cx);
    assert_selected_shortcut_expanded(&view, cx);
}

#[gpui_kit::test]
fn left_and_right_move_the_cursor_in_a_search(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    enter_query(window, "rdo", cx);
    for key in ["left", "left", "left", "right"] {
        send_key(window, key, cx);
    }
    assert!(app_states(&view, cx).iter().all(|(_, _, collapsed)| !collapsed));
    enter_query(window, "e", cx);
    assert_eq!(cx.read(|cx| view.read(cx).query_text().to_owned()), "redo");
    assert_eq!(
        cx.read(|cx| view.read(cx).footer_keys()),
        ["Details ↵", "Move… ⌘E", "Actions ⌘K"]
    );
    send_key(window, "cmd-.", cx);
    assert_eq!(cx.read(|cx| view.read(cx).footer_keys()), ["Expand ↵", "Expand All ⌘."]);
}

#[gpui_kit::test]
fn left_and_right_move_the_cursor_in_the_filter(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    send_key(window, "cmd-p", cx);
    enter_query(window, "indr", cx);
    for key in ["left", "left", "left", "left", "right", "left"] {
        send_key(window, key, cx);
    }
    enter_query(window, "f", cx);
    for key in ["right", "right", "right"] {
        send_key(window, key, cx);
    }
    enter_query(window, "e", cx);
    send_key(window, "enter", cx);
    assert_eq!(
        cx.read(|cx| view.read(cx).filter().clone()),
        Filter::App("Finder".to_owned())
    );
}

#[gpui_kit::test]
fn an_overridden_collapse_key_works_in_a_search(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_overriding("[actions.collapse]\nkeys = \"cmd-j\"\n", cx);

    send_key(window, "left", cx);
    assert_selected_shortcut_expanded(&view, cx);
    enter_query(window, "redo", cx);
    send_key(window, "cmd-j", cx);
    assert!(app_states(&view, cx)[0].2);
}

#[gpui_kit::test]
fn cmd_dot_collapses_all_then_expands_all(cx: &mut TestAppContext) {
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
    send_key(window, "cmd-.", cx);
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
    let bin = dir.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let slow = bin.join("slow");
    write_script(&slow, &format!("{}exit 1", held(dir.path())));
    let missing = dir.path().join("missing");
    write_sources_config(dir.path(), &slow, &slow, &slow, &missing, &missing);
    let empty_config = Config::load(dir.path(), &dir.path().join("data")).unwrap();
    let (window, view) = launch_with(cx, empty_config);

    // 1. First start, no cache, sources running.
    assert_eq!(
        cx.read(|cx| view.read(cx).empty_state()),
        Some(("Reading shortcuts…".to_string(), String::new()))
    );
    answer(dir.path());
    wait_refresh_done(&view, cx);

    // 4. No shortcuts and every source failed (the scripts exit 1 and the files are missing).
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
    let _ = window;
}

#[gpui_kit::test]
fn the_footer_shows_each_states_keys(cx: &mut TestAppContext) {
    let (_dir, window, view, _) = launch_planned(cx);

    assert_eq!(
        cx.read(|cx| view.read(cx).footer_keys()),
        ["Details ↵", "Move… ⌘E", "Collapse ←", "Actions ⌘K"]
    );

    send_key(window, "left", cx);
    assert_eq!(cx.read(|cx| view.read(cx).footer_keys()), ["Expand →", "Expand All ⌘."]);

    send_key(window, "right", cx);
    update_view(window, &view, cx, |v, window, cx| {
        v.set_filter(Filter::Status(Status::Planned), window, cx);
    });
    assert_eq!(
        cx.read(|cx| view.read(cx).footer_keys()),
        ["Details ↵", "Copy Change List ⌘↵", "Remove ⌘⌫"]
    );

    update_view(window, &view, cx, |v, window, cx| {
        v.set_filter(Filter::All, window, cx);
    });
    send_key(window, "cmd-e", cx);
    assert_eq!(cx.read(|cx| view.read(cx).footer_keys()), ["Cancel esc"]);

    send_key(window, "ctrl-alt-g", cx);
    assert_eq!(
        cx.read(|cx| view.read(cx).footer_keys()),
        ["Add to Plan ↵", "Cancel esc"]
    );
}

#[gpui_kit::test]
fn shows_the_cache_before_any_source_answers(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let config = fixture_script_config(dir.path(), true, true, None);
    let (window, view) = launch_with(cx, config);

    draw(window, cx);
    cx.read(|cx| {
        let v = view.read(cx);
        assert!(v.is_refreshing(), "the sources have not answered");
        assert!(v.status_text().starts_with("Refreshing…"), "{}", v.status_text());
        assert!(v.outline().results > 0, "cached rows must show immediately");
    });

    // Typing filters the cached list before any source answers.
    enter_query(window, "redo", cx);
    cx.read(|cx| {
        let v = view.read(cx);
        assert!(v.is_refreshing(), "typing must not wait for sources");
        let apps: Vec<&str> = v
            .outline()
            .lines
            .iter()
            .filter_map(|l| match l {
                Line::App(a) => Some(a.app.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(apps, ["neovim"]);
    });

    answer(dir.path());
    wait_refresh_done(&view, cx);
}

#[gpui_kit::test]
fn a_refresh_keeps_your_place(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);

    enter_query(window, "ctrl", cx);
    let second_app = collapse_second_app_and_pick_second_row(window, &view, cx);
    send_key(window, "enter", cx); // open details pane

    let before = cx.read(|cx| {
        let v = view.read(cx);
        let Line::Shortcut(ix) = v.outline().lines[v.selected().unwrap()] else {
            panic!("expected shortcut selected");
        };
        let s = &v.board().entries()[ix].shortcut;
        (s.app.clone(), s.name.clone(), s.keys.clone(), v.selected().unwrap())
    });

    // Apply a refreshed Ghostty source that inserts a brand-new matching shortcut above the selected one.
    let mut updated = fixture_sources().remove(&Source::Ghostty).unwrap();
    updated.insert(
        0,
        Shortcut {
            app: "Ghostty".to_string(),
            name: "AAA Fresh Ctrl Action".to_string(),
            keys: Keys::parse("ctrl+z").unwrap(),
            source: Source::Ghostty,
            bundle: None,
            group: None,
            detail: None,
            defined_in: None,
            change: None,
            id: None,
            system_wide: false,
            unread_default: false,
            file: None,
        },
    );

    update_view(window, &view, cx, |v, window, cx| {
        v.apply(
            Source::Ghostty,
            Ok(read::Read {
                shortcuts: updated,
                skipped: 0,
            }),
            window,
            cx,
        );
    });

    let apps_after = app_states(&view, cx);
    assert!(apps_after.iter().any(|(name, _, c)| name == &second_app && *c));
    cx.read(|cx| {
        let v = view.read(cx);
        assert_eq!(v.query_text(), "ctrl");
        assert_eq!(v.pane(), Pane::Details);
        let Line::Shortcut(ix) = v.outline().lines[v.selected().unwrap()] else {
            panic!("expected shortcut selected after refresh");
        };
        let s = &v.board().entries()[ix].shortcut;
        assert_eq!((&s.app, &s.name, &s.keys), (&before.0, &before.1, &before.2));
    });
}

fn apply_source(
    window: AnyWindowHandle,
    view: &Entity<ShortcutsView>,
    source: Source,
    result: Result<read::Read, ScanError>,
    cx: &mut TestAppContext,
) {
    update_view(window, view, cx, |v, window, cx| v.apply(source, result, window, cx));
}

#[gpui_kit::test]
fn a_failed_source_keeps_its_rows(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    let initial_count = cx.read(|cx| view.read(cx).outline().results);

    apply_source(
        window,
        &view,
        Source::Keyclash,
        Err(ScanError::Missing("Keyclash".to_string())),
        cx,
    );
    cx.read(|cx| {
        let v = view.read(cx);
        assert_eq!(v.outline().results, initial_count);
        assert!(v.status_text().starts_with("Keyclash Missing"), "{}", v.status_text());
        assert_eq!(v.notice_count(), 1);
    });

    // Same failure again must not emit a second notice.
    apply_source(
        window,
        &view,
        Source::Keyclash,
        Err(ScanError::Missing("Keyclash".to_string())),
        cx,
    );
    assert_eq!(cx.read(|cx| view.read(cx).notice_count()), 1);

    // A second source failing changes the footer to "2 Sources Failed".
    apply_source(
        window,
        &view,
        Source::Ghostty,
        Err(ScanError::Failed {
            what: "Ghostty".to_string(),
            why: "boom".to_string(),
        }),
        cx,
    );
    assert!(
        cx.read(|cx| view.read(cx).status_text())
            .starts_with("2 Sources Failed")
    );

    // Success clears both failures back to Ready.
    let keyclash_rows = fixture_sources().remove(&Source::Keyclash).unwrap();
    let ghostty_rows = fixture_sources().remove(&Source::Ghostty).unwrap();
    update_view(window, &view, cx, |v, window, cx| {
        v.apply(
            Source::Keyclash,
            Ok(read::Read {
                shortcuts: keyclash_rows,
                skipped: 0,
            }),
            window,
            cx,
        );
        v.apply(
            Source::Ghostty,
            Ok(read::Read {
                shortcuts: ghostty_rows,
                skipped: 0,
            }),
            window,
            cx,
        );
    });
    assert!(cx.read(|cx| view.read(cx).status_text()).starts_with("Ready"));
}

#[gpui_kit::test]
fn one_refresh_at_a_time(cx: &mut TestAppContext) {
    let (dir, count_file, window, view) = launch_counting(cx, true);

    // Startup already started one refresh; calling refresh again while running must be ignored.
    update_view(window, &view, cx, |v, window, cx| {
        v.refresh(window, cx);
        v.refresh(window, cx);
    });
    answer(dir.path());
    wait_refresh_done(&view, cx);

    let runs = fs::read_to_string(&count_file).unwrap().lines().count();
    assert_eq!(runs, 1, "concurrent refresh requests must run keyclash only once");
}

#[gpui_kit::test]
fn a_stale_scan_refreshes_when_shown(cx: &mut TestAppContext) {
    let (_dir, count_file, window, view) = launch_counting(cx, false);
    wait_refresh_done(&view, cx);
    assert_eq!(fs::read_to_string(&count_file).unwrap().lines().count(), 1);

    // Fresh scan: shown() does not refresh.
    update_view(window, &view, cx, |v, window, cx| {
        v.shown(ghostty_seen(), window, cx);
    });
    wait_refresh_done(&view, cx);
    assert_eq!(fs::read_to_string(&count_file).unwrap().lines().count(), 1);

    // Stale scan (> 1 hour old): shown() triggers a refresh.
    let two_hours_ago = SystemTime::now() - Duration::from_secs(7200);
    update_view(window, &view, cx, |v, window, cx| {
        v.set_scanned_at_for_test(Some(two_hours_ago));
        v.shown(ghostty_seen(), window, cx);
    });
    wait_refresh_done(&view, cx);
    assert_eq!(fs::read_to_string(&count_file).unwrap().lines().count(), 2);
}

#[gpui_kit::test]
fn kbx_in_front_keeps_the_last_app(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    assert_eq!(app_states(&view, cx)[0].0, "Ghostty");

    // Showing while kbx itself is in front keeps Ghostty first.
    let kbx_seen = Seen {
        front: Some(RunningApp {
            name: "kbx".to_string(),
            bundle: Some(APP_ID.to_string()),
        }),
        running: ghostty_seen().running,
    };
    update_view(window, &view, cx, |v, window, cx| v.shown(kbx_seen, window, cx));
    assert_eq!(app_states(&view, cx)[0].0, "Ghostty");

    // Showing with no known front app keeps Ghostty first.
    let unknown_seen = Seen {
        front: None,
        running: ghostty_seen().running,
    };
    update_view(window, &view, cx, |v, window, cx| v.shown(unknown_seen, window, cx));
    assert_eq!(app_states(&view, cx)[0].0, "Ghostty");

    // Showing over an app with no known shortcuts starts with fn layer.
    let calc_seen = Seen {
        front: Some(RunningApp {
            name: "Calculator".to_string(),
            bundle: Some("com.apple.calculator".to_string()),
        }),
        running: ghostty_seen().running,
    };
    update_view(window, &view, cx, |v, window, cx| v.shown(calc_seen, window, cx));
    assert_eq!(app_states(&view, cx)[0].0, "fn layer");
}

#[gpui_kit::test]
fn showing_resets_the_view(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    enter_query(window, "cmd", cx);
    let _ = collapse_second_app_and_pick_second_row(window, &view, cx);
    let kept_selection = cx.read(|cx| view.read(cx).selected());
    assert!(app_states(&view, cx).iter().any(|(_, _, c)| *c));

    // Same front app: expands all, keeps search and selection.
    update_view(window, &view, cx, |v, window, cx| {
        v.shown(ghostty_seen(), window, cx);
    });
    assert!(app_states(&view, cx).iter().all(|(_, _, c)| !*c));
    assert_eq!(cx.read(|cx| view.read(cx).query_text().to_string()), "cmd");
    assert_eq!(cx.read(|cx| view.read(cx).selected()), kept_selection);

    // Different front app: selects first line.
    let finder_seen = Seen {
        front: Some(RunningApp {
            name: "Finder".to_string(),
            bundle: Some("com.apple.finder".to_string()),
        }),
        running: ghostty_seen().running,
    };
    update_view(window, &view, cx, |v, window, cx| {
        v.shown(finder_seen, window, cx);
    });
    assert_eq!(app_states(&view, cx)[0].0, "Finder");
    let first = cx.read(|cx| view.read(cx).outline().step(None, 0));
    assert_eq!(cx.read(|cx| view.read(cx).selected()), first);
}

#[gpui_kit::test]
fn enter_opens_and_closes_details(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    assert!(!cx.read(|cx| view.read(cx).is_showing_details()));

    send_key(window, "enter", cx);
    assert!(cx.read(|cx| view.read(cx).is_showing_details()));

    send_key(window, "enter", cx);
    assert!(!cx.read(|cx| view.read(cx).is_showing_details()));
}

#[gpui_kit::test]
fn escape_closes_details_then_hides_kbx(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    let hides = count_hides(window, &view, cx);

    send_key(window, "enter", cx);
    assert!(cx.read(|cx| view.read(cx).is_showing_details()));
    assert_eq!(hides.load(Ordering::Relaxed), 0);

    send_key(window, "escape", cx);
    assert!(!cx.read(|cx| view.read(cx).is_showing_details()));
    assert_eq!(hides.load(Ordering::Relaxed), 0, "first Esc closes details only");

    send_key(window, "escape", cx);
    assert_eq!(hides.load(Ordering::Relaxed), 1, "second Esc hides kbx");
}

#[gpui_kit::test]
fn details_follow_the_selection(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    send_key(window, "enter", cx);
    assert!(cx.read(|cx| view.read(cx).is_showing_details()));
    let first_sections = cx.read(|cx| view.read(cx).details_sections());
    let first_sel = cx.read(|cx| view.read(cx).selected());

    send_key(window, "down", cx);
    assert!(cx.read(|cx| view.read(cx).is_showing_details()));
    assert_ne!(cx.read(|cx| view.read(cx).selected()), first_sel);
    let second_sections = cx.read(|cx| view.read(cx).details_sections());
    assert_ne!(first_sections, second_sections);
}

#[gpui_kit::test]
fn lists_all_apps_statuses_then_apps(cx: &mut TestAppContext) {
    use kbx_app::shortcuts_view::filter::{self, RowLead};
    use kbx_domain::outline::AppLine;

    let (_dir, window, view) = launch_cached(cx);
    let catalog = Catalog::default();

    let (page, filters, list_apps, total_shortcuts) = cx.read(|cx| {
        let v = view.read(cx);
        let apps: Vec<AppLine> = v
            .outline()
            .lines
            .iter()
            .filter_map(|line| match line {
                Line::App(app) => Some(app.clone()),
                _ => None,
            })
            .collect();
        let (page, filters) = filter::page(v.board(), &apps, v.filter(), &catalog.messages);
        (page, filters, apps, v.board().entries().len())
    });

    let rows: Vec<_> = page.sections.iter().flat_map(|s| s.rows.iter()).collect();
    assert_eq!(rows.len(), filters.len());

    // First row: All Apps, checked, total count.
    assert_eq!(rows[0].label, "All Apps");
    assert_eq!(rows[0].count, Some(total_shortcuts));
    assert!(rows[0].checked);
    assert_eq!(filters[0], Filter::All);

    // Next four rows: statuses in order, unchecked, with status leads and counts matching filtered results.
    for (idx, status) in Status::ALL.into_iter().enumerate() {
        let row = rows[1 + idx];
        assert!(!row.checked);
        assert_eq!(row.lead, Some(RowLead::Status(status)));
        assert_eq!(filters[1 + idx], Filter::Status(status));
        let counted = row.count.unwrap();

        update_view(window, &view, cx, |v, window, cx| {
            v.set_filter(Filter::Status(status), window, cx);
        });
        assert_eq!(
            cx.read(|cx| view.read(cx).outline().results),
            counted,
            "choosing {status:?} must show exactly the shortcuts counted beside it"
        );
    }

    // Remaining rows: apps in the list's exact order, unchecked, with counts matching AppLine.
    let app_rows = &rows[5..];
    let app_filters = &filters[5..];
    assert_eq!(app_rows.len(), list_apps.len());
    for ((row, flt), app) in app_rows.iter().zip(app_filters).zip(&list_apps) {
        assert_eq!(row.label, app.app);
        assert_eq!(row.count, Some(app.count));
        assert!(!row.checked);
        assert!(matches!(row.lead, Some(RowLead::AppIcon(_))));
        assert_eq!(*flt, Filter::App(app.app.clone()));
    }
}

#[gpui_kit::test]
fn cmd_p_filters_by_an_app(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    let hides = count_hides(window, &view, cx);

    send_key(window, "cmd-p", cx);
    assert!(cx.read(|cx| view.read(cx).is_filter_open()));

    // Esc closes the filter first, without hiding kbx.
    send_key(window, "escape", cx);
    assert!(!cx.read(|cx| view.read(cx).is_filter_open()));
    assert_eq!(hides.load(Ordering::Relaxed), 0);
    assert_eq!(cx.read(|cx| view.read(cx).filter().clone()), Filter::All);

    // Open filter, type "Finder", press Enter.
    choose_filter(window, "Finder", cx);

    cx.read(|cx| {
        let v = view.read(cx);
        assert!(!v.is_filter_open());
        assert_eq!(v.filter(), &Filter::App("Finder".to_string()));
        assert_eq!(v.filter_label(), "Finder");
    });
    let apps = app_states(&view, cx);
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].0, "Finder");
}

#[gpui_kit::test]
fn opens_on_all_apps_every_time(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);

    choose_filter(window, "Finder", cx);
    assert_eq!(
        cx.read(|cx| view.read(cx).filter().clone()),
        Filter::App("Finder".to_string())
    );

    update_view(window, &view, cx, |v, window, cx| {
        v.shown(ghostty_seen(), window, cx);
    });
    cx.read(|cx| {
        let v = view.read(cx);
        assert_eq!(v.filter(), &Filter::All);
        assert_eq!(v.filter_label(), "All Apps");
    });
}

#[gpui_kit::test]
fn free_keys_follow_the_filtered_app(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    enter_query(window, "cmd shift", cx);
    cx.read(|cx| {
        assert!(matches!(
            view.read(cx).outline().lines.first(),
            Some(Line::FreeHeading { app }) if app == "Ghostty"
        ));
    });

    choose_filter(window, "Finder", cx);

    cx.read(|cx| {
        let v = view.read(cx);
        let lines = &v.outline().lines;
        assert!(
            matches!(lines.first(), Some(Line::FreeHeading { app }) if app == "Finder"),
            "expected Free Keys for Finder, got {:?}",
            lines.first()
        );
        let shown: Vec<Keys> = lines
            .iter()
            .filter_map(|l| match l {
                Line::Free(ks) => Some(ks.clone()),
                _ => None,
            })
            .flatten()
            .collect();
        let mods = kbx_domain::find::Query::parse("cmd shift").only_modifiers().unwrap();
        assert_eq!(shown, v.board().free("Finder", mods));
    });
}

/// ⌘K, `action`, ↵.
fn run_action(window: AnyWindowHandle, action: &'static str, cx: &mut TestAppContext) {
    send_key(window, "cmd-k", cx);
    enter_query(window, action, cx);
    send_key(window, "enter", cx);
}

fn selected_shortcut(view: &Entity<ShortcutsView>, cx: &mut TestAppContext) -> Shortcut {
    let Some(Line::Shortcut(ix)) = selected_line(view, cx) else {
        panic!("a shortcut is selected");
    };
    cx.read(|cx| view.read(cx).board().entries()[ix].shortcut.clone())
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.read_from_clipboard().and_then(|item| item.text())
}

fn last_notice(view: &Entity<ShortcutsView>, cx: &mut TestAppContext) -> Option<String> {
    cx.read(|cx| view.read(cx).last_notice().map(str::to_owned))
}

#[gpui_kit::test]
fn copies_the_keys(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    enter_query(window, "new window", cx);
    let shortcut = selected_shortcut(&view, cx);

    run_action(window, "Copy Keys", cx);
    assert_eq!(clipboard(cx), Some(shortcut.keys.pretty()));
    assert_eq!(last_notice(&view, cx).as_deref(), Some("Copied to clipboard"));
    assert!(!cx.read(|cx| view.read(cx).is_actions_open()));

    run_action(window, "Copy Name", cx);
    assert_eq!(clipboard(cx), Some(shortcut.name));
}

#[gpui_kit::test]
fn a_screens_keys_follow_the_catalog(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_overriding(
        "[screens.shortcuts]\nenter = \"copy-keys\"\ncmd-enter = \"details\"\n",
        cx,
    );

    assert_eq!(
        cx.read(|cx| view.read(cx).footer_keys()),
        ["Copy Keys ↵", "Details ⌘↵", "Move… ⌘E", "Collapse ←", "Actions ⌘K"]
    );
    let shortcut = selected_shortcut(&view, cx);
    send_key(window, "enter", cx);
    assert_eq!(clipboard(cx), Some(shortcut.keys.pretty()));
    assert!(!cx.read(|cx| view.read(cx).is_showing_details()));
    send_key(window, "cmd-enter", cx);
    assert!(cx.read(|cx| view.read(cx).is_showing_details()));
}

#[gpui_kit::test]
fn the_actions_act_on_the_list(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);

    run_action(window, "Details", cx);
    assert!(cx.read(|cx| view.read(cx).is_showing_details()));

    run_action(window, "Collapse All", cx);
    assert_every_app_collapsed(&view, true, cx);
    run_action(window, "Expand All", cx);
    assert_every_app_collapsed(&view, false, cx);

    send_key(window, "cmd-k", cx);
    send_key(window, "escape", cx);
    assert!(!cx.read(|cx| view.read(cx).is_actions_open()), "Esc closes the panel");
    run_action(window, "Collapse", cx);
    assert_selected_collapsed_app(&view, "Ghostty", cx);
}

#[gpui_kit::test]
fn quit_asks_the_app_to_quit(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    let quits = count_quits(window, &view, cx);
    run_action(window, "Quit", cx);
    assert_eq!(quits.load(Ordering::Relaxed), 1);
    send_key(window, "cmd-q", cx);
    assert_eq!(quits.load(Ordering::Relaxed), 2);
}

#[gpui_kit::test]
fn opens_where_a_shortcut_is_defined(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let _ = cached_config(dir.path(), true);
    let opened = dir.path().join("opened");
    let editor = dir.path().join("bin/editor");
    write_script(&editor, &format!("echo \"$1\" > \"{}\"", opened.display()));
    let prefs = dir.path().join(".config/kbx/config.toml");
    let text = fs::read_to_string(&prefs).unwrap();
    fs::write(&prefs, format!("{text}editor = \"{} {{file}}\"\n", editor.display())).unwrap();
    let config = Config::load(dir.path(), &dir.path().join("data")).unwrap();
    let (window, view) = launch_with(cx, config);
    wait_refresh_done(&view, cx);

    choose_filter(window, "fn layer", cx);
    let file = selected_shortcut(&view, cx).file.unwrap();
    run_action(window, "Open Where Defined", cx);
    for _ in 0..200 {
        if fs::read_to_string(&opened).is_ok_and(|text| !text.is_empty()) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(fs::read_to_string(&opened).unwrap().trim(), file.display().to_string());
}

#[gpui_kit::test]
fn copies_the_change_list(cx: &mut TestAppContext) {
    let (_dir, window, view, _) = launch_planned(cx);
    let expected = cx.read(|cx| {
        let v = view.read(cx);
        let shortcuts: Vec<Shortcut> = v.board().entries().iter().map(|e| e.shortcut.clone()).collect();
        v.plan().change_list(&shortcuts, v.board().contexts())
    });
    run_action(window, "Copy Change List", cx);
    assert_eq!(clipboard(cx), Some(expected.clone()));
    assert!(expected.contains("→ ⌃ ⌥ G"), "{expected}");
}

#[gpui_kit::test]
fn refresh_reads_the_sources_again(cx: &mut TestAppContext) {
    let (dir, count_file, window, view) = launch_counting(cx, true);
    answer(dir.path());
    wait_refresh_done(&view, cx);
    let runs = || fs::read_to_string(&count_file).unwrap().lines().count();
    assert_eq!(runs(), 1);

    fs::remove_file(dir.path().join("answer")).unwrap();
    send_key(window, "cmd-r", cx);
    send_key(window, "cmd-r", cx);
    answer(dir.path());
    wait_refresh_done(&view, cx);
    assert_eq!(runs(), 2, "the second ⌘R came during the first");

    run_action(window, "Refresh", cx);
    wait_refresh_done(&view, cx);
    assert_eq!(runs(), 3);
}

#[gpui_kit::test]
fn a_theme_previews_and_escape_restores_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let config = cached_config(dir.path(), true);
    kbx_app::theme::folder::seed(&config.themes_dir()).unwrap();
    let preferences = config.preferences().to_path_buf();
    let (window, view) = launch_with(cx, config);
    let colour = || kbx_app::theme::active_palette().role("window").hex();
    let native = colour();

    run_action(window, "Theme", cx);
    assert_eq!(colour(), native, "it opens on the theme in use");
    send_key(window, "down", cx);
    assert_ne!(colour(), native, "moving previews");
    send_key(window, "escape", cx);
    assert_eq!(colour(), native, "Esc restores");

    run_action(window, "Theme", cx);
    send_key(window, "down", cx);
    update_view(window, &view, cx, |v, window, cx| v.shown(ghostty_seen(), window, cx));
    assert_eq!(colour(), native, "showing kbx again restores");

    run_action(window, "Theme", cx);
    send_key(window, "down", cx);
    let previewed = colour();
    send_key(window, "enter", cx);
    assert_eq!(colour(), previewed, "↵ keeps it");
    assert!(fs::read_to_string(&preferences).unwrap().contains("theme = "));
    kbx_app::theme::set_active(kbx_app::theme::folder::native());
}

/// Presses each character of `text`.
fn type_keys(window: AnyWindowHandle, text: &str, cx: &mut TestAppContext) {
    for typed in text.chars() {
        let key = if typed == ' ' {
            "space".to_owned()
        } else {
            typed.to_string()
        };
        cx.update_window(window, |_, window, cx| window.press(&key, cx))
            .unwrap();
    }
    cx.run_until_parked();
}

/// The new keys in the move pane, as text.
fn new_keys(view: &Entity<ShortcutsView>, cx: &mut TestAppContext) -> Option<String> {
    cx.read(|cx| {
        view.read(cx)
            .moving()
            .and_then(|m| m.keys.as_ref().map(Keys::to_string))
    })
}

/// The move pane's headings.
fn move_titles(view: &Entity<ShortcutsView>, cx: &mut TestAppContext) -> Vec<String> {
    cx.read(|cx| view.read(cx).move_sections().into_iter().map(|s| s.title).collect())
}

fn planned_count(view: &Entity<ShortcutsView>, cx: &mut TestAppContext) -> usize {
    cx.read(|cx| view.read(cx).plan().moves().len())
}

fn read_of(shortcuts: Vec<Shortcut>) -> read::Read {
    read::Read { shortcuts, skipped: 0 }
}

/// Ghostty's shortcuts without `gone`.
fn ghostty_without(gone: &Shortcut) -> Vec<Shortcut> {
    let mut rows = fixture_sources().remove(&Source::Ghostty).unwrap();
    rows.retain(|row| row != gone);
    rows
}

/// As [`launch_cached`], with the first shortcut (last here) being moved to ⌃⌥M.
fn launch_moving(cx: &mut TestAppContext) -> (tempfile::TempDir, AnyWindowHandle, Entity<ShortcutsView>, Shortcut) {
    let (dir, window, view) = launch_cached(cx);
    let moved = selected_shortcut(&view, cx);
    send_key(window, "cmd-e", cx);
    send_key(window, "ctrl-alt-m", cx);
    (dir, window, view, moved)
}

#[gpui_kit::test]
fn cmd_e_captures_the_next_combination(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    send_key(window, "cmd-e", cx);
    assert_eq!(cx.read(|cx| view.read(cx).pane()), Pane::Move);
    assert_eq!(new_keys(&view, cx), None);

    send_key(window, "ctrl-alt-m", cx);
    assert_eq!(new_keys(&view, cx).as_deref(), Some("ctrl+opt+m"));
    assert_eq!(move_titles(&view, cx), ["Free"]);

    send_key(window, "ctrl-alt-j", cx);
    assert_eq!(
        new_keys(&view, cx).as_deref(),
        Some("ctrl+opt+j"),
        "the last one counts"
    );
}

#[gpui_kit::test]
fn kbx_own_keys_are_captured_not_run(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    let quits = count_quits(window, &view, cx);
    send_key(window, "cmd-e", cx);
    for (key, want) in [
        ("cmd-r", "cmd+r"),
        ("cmd-k", "cmd+k"),
        ("cmd-p", "cmd+p"),
        ("cmd-q", "cmd+q"),
        ("cmd-e", "cmd+e"),
        ("cmd-.", "cmd+."),
        ("shift-cmd-.", "shift+cmd+."),
        ("cmd-backspace", "cmd+delete"),
        ("cmd-enter", "cmd+enter"),
        ("cmd-up", "cmd+up"),
    ] {
        send_key(window, key, cx);
        assert_eq!(new_keys(&view, cx).as_deref(), Some(want));
        cx.read(|cx| {
            let v = view.read(cx);
            assert_eq!(v.pane(), Pane::Move, "{key}");
            assert!(!v.is_refreshing(), "{key}");
            assert!(!v.is_actions_open() && !v.is_filter_open(), "{key}");
        });
    }
    assert_eq!(quits.load(Ordering::Relaxed), 0);
    assert!(app_states(&view, cx).iter().all(|(_, _, collapsed)| !collapsed));
}

#[gpui_kit::test]
fn typed_words_are_keys(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    for (text, want) in [
        ("fn g", Some("fn+g")),
        ("space s d", Some("space s d")),
        ("xyzzy", None),
    ] {
        send_key(window, "cmd-e", cx);
        type_keys(window, text, cx);
        assert_eq!(new_keys(&view, cx).as_deref(), want, "{text}");
        cx.read(|cx| assert_eq!(view.read(cx).query_text(), "", "the search does not hear it"));
        if want.is_some() {
            send_key(window, "escape", cx);
        }
    }
    send_key(window, "enter", cx);
    assert_eq!(
        cx.read(|cx| view.read(cx).pane()),
        Pane::Move,
        "↵ does nothing without keys"
    );
    assert_eq!(planned_count(&view, cx), 0);

    for _ in 0.."xyzzy".len() {
        send_key(window, "backspace", cx);
    }
    type_keys(window, "f5", cx);
    assert_eq!(new_keys(&view, cx).as_deref(), Some("f5"), "⌫ deleted the text");
}

#[gpui_kit::test]
fn enter_plans_and_escape_cancels(cx: &mut TestAppContext) {
    let (_dir, window, view, moved) = launch_moving(cx);
    send_key(window, "escape", cx);
    assert_eq!(cx.read(|cx| view.read(cx).pane()), Pane::None);
    assert_eq!(planned_count(&view, cx), 0);

    run_action(window, "Move", cx);
    send_key(window, "ctrl-alt-m", cx);
    send_key(window, "enter", cx);
    assert_eq!(selected_shortcut(&view, cx), moved, "it stays selected");
    let to = Keys::parse("ctrl opt m").unwrap();
    cx.read(|cx| {
        let v = view.read(cx);
        assert_eq!(v.plan().target(&moved), Some(&to));
        assert!(v.is_showing_details());
        let entry = v.board().entries().iter().find(|e| e.shortcut == moved).unwrap();
        assert_eq!(entry.keys(), &to, "the row");
        let Line::App(ghostty) = &v.outline().lines[0] else {
            panic!("the heading comes first");
        };
        assert_eq!(ghostty.totals[3], 1, "the heading");
        let ctrl_opt = to.chords()[0].mods;
        assert!(!v.board().free("Ghostty", ctrl_opt).contains(&to), "the free keys");
    });
    choose_filter(window, "Planned", cx);
    assert_eq!(cx.read(|cx| view.read(cx).outline().results), 1, "the filter");
}

#[gpui_kit::test]
fn a_clash_is_said_but_allowed(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    let moved = selected_shortcut(&view, cx);
    let taken = cx.read(|cx| {
        let board = view.read(cx).board();
        let macos = board.entries().iter().find(|e| {
            let keys = &e.shortcut.keys;
            e.shortcut.app == "macOS"
                && keys.chords().len() == 1
                && board.contexts().same_result.iter().all(|k| k != keys)
        });
        macos.unwrap().shortcut.keys.to_string()
    });
    send_key(window, "cmd-e", cx);
    type_keys(window, &taken.replace('+', " "), cx);
    assert_eq!(new_keys(&view, cx).as_deref(), Some(taken.as_str()));
    assert_eq!(move_titles(&view, cx)[0], "Clashes Here");
    send_key(window, "enter", cx);
    assert_eq!(
        cx.read(|cx| view.read(cx).plan().target(&moved).map(Keys::to_string)),
        Some(taken)
    );
}

#[gpui_kit::test]
fn clicking_a_free_key_uses_it(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    send_key(window, "cmd-e", cx);
    let free = cx.read(|cx| view.read(cx).moving().unwrap().free[0].clone());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(format!("free-{free}"), cx);
    })
    .unwrap();
    assert_eq!(new_keys(&view, cx), Some(free.to_string()));
    assert_eq!(move_titles(&view, cx), ["Free"]);
}

#[gpui_kit::test]
fn escape_cancels_before_anything_else(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    let hides = count_hides(window, &view, cx);
    send_key(window, "enter", cx);
    send_key(window, "cmd-e", cx);
    send_key(window, "escape", cx);
    assert_eq!(
        cx.read(|cx| view.read(cx).pane()),
        Pane::Details,
        "the details were open"
    );
    assert_eq!(hides.load(Ordering::Relaxed), 0);
    enter_query(window, "redo", cx);
    assert_eq!(
        cx.read(|cx| view.read(cx).query_text().to_owned()),
        "redo",
        "typing searches again"
    );
}

#[gpui_kit::test]
fn a_move_in_progress_survives_a_refresh(cx: &mut TestAppContext) {
    let (_dir, window, view, moved) = launch_moving(cx);

    let mut rows = fixture_sources().remove(&Source::Ghostty).unwrap();
    let mut fresh = rows[0].clone();
    fresh.name = "AAA Fresh".to_owned();
    fresh.keys = Keys::parse("ctrl+z").unwrap();
    rows.insert(0, fresh);
    apply_source(window, &view, Source::Ghostty, Ok(read_of(rows)), cx);
    update_view(window, &view, cx, |v, window, cx| v.shown(ghostty_seen(), window, cx));

    assert_eq!(new_keys(&view, cx).as_deref(), Some("ctrl+opt+m"));
    cx.read(|cx| {
        let v = view.read(cx);
        assert_eq!(v.pane(), Pane::Move);
        assert_eq!(v.board().entries()[v.moving().unwrap().entry].shortcut, moved);
    });
    send_key(window, "enter", cx);
    assert_eq!(planned_count(&view, cx), 1);
}

#[gpui_kit::test]
fn a_move_offers_a_row_of_free_keys_for_each_set(cx: &mut TestAppContext) {
    let (_dir, _window, view, _moved) = launch_moving(cx);
    assert_eq!(cx.read(|cx| view.read(cx).moving().unwrap().free.len()), 4 * 8);
}

#[gpui_kit::test]
fn a_range_keeps_its_digits(cx: &mut TestAppContext) {
    let (_dir, window, view) = launch_cached(cx);
    enter_query(window, "go to space", cx);
    send_key(window, "cmd-e", cx);
    assert!(cx.read(|cx| view.read(cx).moving().unwrap().free.is_empty()));
    send_key(window, "ctrl-alt-3", cx);
    assert_eq!(new_keys(&view, cx).as_deref(), Some("ctrl+opt+1-0"));
}

#[gpui_kit::test]
fn a_move_survives_a_restart(cx: &mut TestAppContext) {
    let (dir, window, _view, moved) = launch_moving(cx);
    send_key(window, "enter", cx);

    let config = Config::load(dir.path(), &dir.path().join("data")).unwrap();
    let (_, again) = launch_with(cx, config);
    cx.read(|cx| {
        let v = again.read(cx);
        let entry = v.board().entries().iter().find(|e| e.shortcut == moved).unwrap();
        assert_eq!(entry.shortcut.keys, moved.keys);
        assert_eq!(entry.keys().to_string(), "ctrl+opt+m");
        assert!(entry.has(Status::Planned));
    });
}

#[gpui_kit::test]
fn an_applied_move_leaves_after_a_refresh(cx: &mut TestAppContext) {
    let (dir, window, view, moved) = launch_planned(cx);
    let plan_file = Config::load(dir.path(), &dir.path().join("data")).unwrap().plan_file();
    let mut rows = ghostty_without(&moved);

    apply_source(window, &view, Source::Ghostty, Ok(read_of(rows.clone())), cx);
    choose_filter(window, "Planned", cx);
    assert!(matches!(selected_line(&view, cx), Some(Line::NotFound(m)) if m.name == moved.name));
    assert_eq!(planned_count(&view, cx), 1);

    let mut applied = moved;
    applied.keys = Keys::parse("ctrl opt g").unwrap();
    rows.push(applied);
    // Another source that keeps failing does not hold the plan back.
    apply_source(
        window,
        &view,
        Source::Neovim,
        Err(ScanError::Missing("Neovim".to_owned())),
        cx,
    );
    apply_source(window, &view, Source::Ghostty, Ok(read_of(rows)), cx);
    assert_eq!(planned_count(&view, cx), 0);
    assert!(Plan::load(&plan_file).0.is_empty());
}

#[gpui_kit::test]
fn an_applied_move_leaves_when_the_last_source_fails(cx: &mut TestAppContext) {
    let (dir, window, view, moved) = launch_planned(cx);
    let plan_file = Config::load(dir.path(), &dir.path().join("data")).unwrap().plan_file();
    let mut applied = moved.clone();
    applied.keys = Keys::parse("ctrl opt g").unwrap();
    let mut rows = ghostty_without(&moved);
    rows.push(applied);

    update_view(window, &view, cx, |v, window, cx| {
        v.refresh(window, cx);
        for source in [Source::Keyclash, Source::FnLayer, Source::Notes] {
            let kept = fixture_sources().remove(&source).unwrap();
            v.apply(source, Ok(read_of(kept)), window, cx);
        }
        v.apply(Source::Ghostty, Ok(read_of(rows)), window, cx);
        assert_eq!(v.plan().moves().len(), 1, "other sources still run");
        v.apply(
            Source::Neovim,
            Err(ScanError::TimedOut("Neovim".to_owned())),
            window,
            cx,
        );
        assert!(!v.is_refreshing());
        assert!(v.plan().is_empty(), "the last source failed");
    });
    assert!(Plan::load(&plan_file).0.is_empty());
}

#[gpui_kit::test]
fn the_search_hears_again_when_a_moving_shortcut_is_gone(cx: &mut TestAppContext) {
    let (_dir, window, view, moved) = launch_moving(cx);
    update_view(window, &view, cx, |v, window, cx| v.shown(ghostty_seen(), window, cx));
    apply_source(window, &view, Source::Ghostty, Ok(read_of(ghostty_without(&moved))), cx);
    let mut keyclash = fixture_sources().remove(&Source::Keyclash).unwrap();
    keyclash.retain(|s| s.name != moved.name);
    apply_source(window, &view, Source::Keyclash, Ok(read_of(keyclash)), cx);
    assert!(cx.read(|cx| view.read(cx).moving().is_none()));

    type_keys(window, "cmd", cx);
    cx.executor().advance_clock(DEBOUNCE + Duration::from_millis(20));
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| view.read(cx).query_text().to_string()), "cmd");
}

#[gpui_kit::test]
fn the_planned_filter_copies_and_removes(cx: &mut TestAppContext) {
    let (_dir, window, view, moved) = launch_planned(cx);
    send_key(window, "cmd-e", cx);
    send_key(window, "ctrl-alt-m", cx);
    send_key(window, "enter", cx);
    assert_eq!(planned_count(&view, cx), 2);
    let rows = ghostty_without(&moved);
    apply_source(window, &view, Source::Ghostty, Ok(read_of(rows)), cx);

    choose_filter(window, "Planned", cx);
    send_key(window, "cmd-enter", cx);
    let list = clipboard(cx).unwrap();
    assert!(list.contains("→ ⌃ ⌥ M") && list.contains("(Not found)"), "{list}");

    send_key(window, "cmd-backspace", cx);
    assert_eq!(planned_count(&view, cx), 1);
    assert!(matches!(selected_line(&view, cx), Some(Line::NotFound(_))));
    send_key(window, "cmd-backspace", cx);
    assert_eq!(planned_count(&view, cx), 0);
}

#[gpui_kit::test]
fn a_plan_that_cannot_be_saved_says_so(cx: &mut TestAppContext) {
    let (dir, window, view, moved) = launch_moving(cx);
    let data = dir.path().join("data/kbx");
    fs::set_permissions(&data, fs::Permissions::from_mode(0o555)).unwrap();
    send_key(window, "enter", cx);
    fs::set_permissions(&data, fs::Permissions::from_mode(0o755)).unwrap();

    let notice = last_notice(&view, cx).unwrap();
    assert!(notice.starts_with("Couldn’t save the plan"), "{notice}");
    assert!(
        cx.read(|cx| view.read(cx).plan().target(&moved).is_some()),
        "the move stays"
    );
}
