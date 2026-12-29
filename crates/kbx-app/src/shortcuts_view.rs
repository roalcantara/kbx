//! The shortcuts panel root view: cached shortcuts grouped by app, background source loading,
//! live search, collapse/expand, sticky app headings, and keyboard navigation.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui_kit::base::actions::Confirm;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Enter, InputEvent, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{VirtualListScrollHandle, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    Anchor, AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Point, Render, ScrollHandle, ScrollStrategy, Size, Styled as _,
    Subscription, Task, Window, div, size,
};
use kbx_domain::board::{Board, Status};
use kbx_domain::contexts::app_of;
use kbx_domain::find::Query;
use kbx_domain::keys::Keys;
use kbx_domain::merge::merge;
use kbx_domain::outline::{AppLine, Filter, Line, Outline};
use kbx_domain::plan::Plan;
use kbx_domain::read::Read;
use kbx_domain::scan::{LIMIT, ScanError, Snapshot, read as scan_read};
use kbx_domain::shortcut::{Shortcut, Source};

pub mod details;
pub mod filter;
mod footer;
mod header;
mod list;

use crate::APP_ID;
use crate::catalog::Catalog;
use crate::config::Config;
use crate::keys::{
    Back, Collapse, CollapseAll, MoveShortcut, Nav, OpenActions, OpenFilter, Rebuild, RemoveMove, SHORTCUTS_CONTEXT,
    ScreenCmdEnter, ScreenEnter, bind_nav, capture_nav,
};
use crate::mac::{self, RunningApp};
use crate::trace;
use crate::ui::action_panel::{
    PanelHost, PanelPage, PanelState, flat_index, focus_later, matches, popover, scroll_to_visible, view_panel,
};
use crate::ui::app_heading::AppIcon;
use crate::ui::design::{design, panel_frame, pixels};

/// Keystrokes settle this long before a query runs, as in Raycast.
pub const DEBOUNCE: Duration = Duration::from_millis(150);

/// What macOS reported about the front and running apps when the panel opened or was shown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen {
    /// The app currently in front, if known.
    pub front: Option<RunningApp>,
    /// Running apps with a Dock icon.
    pub running: Vec<RunningApp>,
}

/// Which right-hand pane is open beside the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pane {
    /// No right-hand pane.
    #[default]
    None,
    /// Shortcut details pane (↵).
    Details,
    /// Plan-a-move pane (⌘E).
    Move,
}

/// Which floating popover overlay is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Overlay {
    /// No overlay.
    #[default]
    None,
    /// Filter popover (⌘P).
    Filter,
    /// Actions popover (⌘K).
    Actions,
    /// Theme picker submenu.
    Themes,
}

/// Why one source failed in the most recent refresh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceFailure {
    /// The source command or file was missing.
    Missing,
    /// The source failed with a reason.
    Failed(String),
}

/// Stable identity of the selected line, preserved across background refreshes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Kept {
    Shortcut { app: String, name: String, keys: Keys },
    App(String),
    NotFound { app: String, name: String, from: Keys },
}

/// Message sent from a background source thread to the main-thread view.
struct SourceUpdate {
    source: Source,
    result: Result<Read, ScanError>,
    elapsed: Duration,
    installed: Option<BTreeSet<String>>,
}

/// The shortcuts panel root view.
pub struct ShortcutsView {
    config: Config,
    catalog: Rc<Catalog>,
    snapshot: Snapshot,
    plan: Plan,
    installed: BTreeSet<String>,
    front: Option<String>,
    running: Vec<String>,
    bundles: HashMap<String, String>,
    icons_requested: BTreeSet<String>,
    board: Board,
    query_text: String,
    query: Query,
    filter: Filter,
    collapsed: BTreeSet<String>,
    outline: Outline,
    item_sizes: Rc<Vec<Size<Pixels>>>,
    item_offsets: Vec<f32>,
    rebuild_count: usize,
    selected: Option<usize>,
    pane: Pane,
    move_candidate: Option<Keys>,
    overlay: Overlay,
    in_flight: usize,
    failures: BTreeMap<Source, SourceFailure>,
    last_failure_notice: BTreeMap<Source, String>,
    notice_count: usize,
    query_input: Entity<InputState>,
    panel_query: Entity<InputState>,
    panel_selected: usize,
    panel_scroll: ScrollHandle,
    panel_focus: FocusHandle,
    focus: FocusHandle,
    scroll_handle: VirtualListScrollHandle,
    debounce_task: Option<Task<()>>,
    refresh_task: Option<Task<()>>,
    icon_task: Option<Task<()>>,
    on_hide: Box<dyn Fn(&App)>,
    _subscriptions: Vec<Subscription>,
}

impl std::fmt::Debug for ShortcutsView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShortcutsView")
            .field("front", &self.front)
            .field("filter", &self.filter)
            .field("pane", &self.pane)
            .field("overlay", &self.overlay)
            .field("selected", &self.selected)
            .field("in_flight", &self.in_flight)
            .finish_non_exhaustive()
    }
}

impl ShortcutsView {
    /// Opens the shortcuts view on the cached snapshot and saved plan, with `seen` as the active
    /// desktop context, and starts refreshing the five sources in the background.
    pub fn new(config: Config, catalog: Catalog, seen: Seen, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = catalog.messages.search_shortcuts.clone();
        let panel_placeholder = catalog.panel.search.clone();
        let catalog = Rc::new(catalog);
        let snapshot = Snapshot::load(&config.cache_file());
        let (plan, plan_notice) = Plan::load(&config.plan_file());
        if let Some(notice) = plan_notice {
            window.push_notification(notice, cx);
        }

        let query_input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        query_input.update(cx, |input, cx| input.focus(window, cx));
        let input_sub = cx.subscribe_in(&query_input, window, Self::on_query_input_event);

        let panel_query = cx.new(|cx| InputState::new(window, cx).placeholder(panel_placeholder));
        let panel_sub = cx.subscribe_in(&panel_query, window, Self::on_panel_query_event);

        let mut view = Self {
            config,
            catalog: catalog.clone(),
            snapshot,
            plan,
            installed: BTreeSet::new(),
            front: None,
            running: Vec::new(),
            bundles: HashMap::new(),
            icons_requested: BTreeSet::new(),
            board: Board::new(Vec::new(), catalog.contexts.clone(), &Plan::default(), None),
            query_text: String::new(),
            query: Query::default(),
            filter: Filter::All,
            collapsed: BTreeSet::new(),
            outline: Outline::default(),
            item_sizes: Rc::new(Vec::new()),
            item_offsets: Vec::new(),
            rebuild_count: 0,
            selected: None,
            pane: Pane::None,
            move_candidate: None,
            overlay: Overlay::None,
            in_flight: 0,
            failures: BTreeMap::new(),
            last_failure_notice: BTreeMap::new(),
            notice_count: 0,
            query_input,
            panel_query,
            panel_selected: 0,
            panel_scroll: ScrollHandle::new(),
            panel_focus: cx.focus_handle(),
            focus: cx.focus_handle(),
            scroll_handle: VirtualListScrollHandle::new(),
            debounce_task: None,
            refresh_task: None,
            icon_task: None,
            on_hide: Box::new(App::hide),
            _subscriptions: vec![input_sub, panel_sub],
        };
        view.rebuild_with_seen(Some(seen));
        view.rebuild_outline();
        view.selected = view.outline.step(None, 0);
        view.load_missing_icons(window, cx);
        view.refresh(window, cx);
        view
    }

    /// Called each time kbx is shown (⌥K): resets the filter, expands every app, closes panels,
    /// keeps the search/details/move, updates the front/running apps (ignoring kbx itself or
    /// unknown), and refreshes if the last scan is older than an hour.
    pub fn shown(&mut self, seen: Seen, window: &mut Window, cx: &mut Context<Self>) {
        let prev_front = self.front.clone();
        let anchor = self.selection_anchor();

        self.filter = Filter::All;
        self.collapsed.clear();
        self.overlay = Overlay::None;

        self.rebuild_with_seen(Some(seen));
        self.rebuild_outline();

        if self.front == prev_front {
            self.restore_selection(anchor);
        } else {
            self.selected = self.outline.step(None, 0);
            self.scroll_handle.set_offset(Point::default());
        }

        self.query_input.update(cx, |input, cx| input.focus(window, cx));
        self.load_missing_icons(window, cx);
        if self.snapshot.is_stale(SystemTime::now()) {
            self.refresh(window, cx);
        }
        cx.notify();
    }

    /// Starts scanning all five sources off the main thread. Ignored if a refresh is already running.
    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_flight > 0 {
            return;
        }
        self.in_flight = Source::ALL.len();
        cx.notify();

        let places = self.config.places();
        let folders = mac::application_folders();
        let (tx, mut rx) = mpsc::unbounded::<SourceUpdate>();

        for source in Source::ALL {
            let tx = tx.clone();
            let places = places.clone();
            let folders = (source == Source::Notes).then(|| folders.clone());
            thread::spawn(move || {
                let start = Instant::now();
                let installed = folders.map(|f| mac::installed_apps(&f));
                let result = scan_read(source, &places, LIMIT);
                let _ = tx.unbounded_send(SourceUpdate {
                    source,
                    result,
                    elapsed: start.elapsed(),
                    installed,
                });
            });
        }
        drop(tx);

        self.refresh_task = Some(cx.spawn_in(window, async move |view, cx| {
            while let Some(update) = rx.next().await {
                let _ = view.update_in(cx, |this, window, cx| {
                    if let Some(installed) = update.installed {
                        this.installed = installed;
                    }
                    match &update.result {
                        Ok(read) => {
                            trace::source(
                                update.source.label(),
                                read.shortcuts.len(),
                                read.skipped,
                                update.elapsed,
                                cx,
                            );
                        }
                        Err(_) => {
                            trace::source_failed(update.source.label(), update.elapsed, cx);
                        }
                    }
                    this.apply(update.source, update.result, window, cx);
                });
            }
        }));
    }

    /// Applies one source's scan result: keeps previous rows on error, deduplicates failure notices,
    /// rebuilds the board and outline while keeping the selected shortcut, search, collapsed apps,
    /// and open pane intact.
    pub fn apply(
        &mut self,
        source: Source,
        result: Result<Read, ScanError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.in_flight = self.in_flight.saturating_sub(1);
        match result {
            Ok(read) => {
                self.failures.remove(&source);
                self.last_failure_notice.remove(&source);
                self.snapshot.sources.insert(source, read.shortcuts);
                self.snapshot.scanned_at = Some(SystemTime::now());
                let _ = self.snapshot.save(&self.config.cache_file());

                let anchor = self.selection_anchor();
                self.rebuild_with_seen(None);
                if self.in_flight == 0 && self.failures.is_empty() {
                    let shortcuts: Vec<Shortcut> = self.board.entries().iter().map(|e| e.shortcut.clone()).collect();
                    let before = self.plan.clone();
                    self.plan.settle(&shortcuts);
                    if self.plan != before {
                        let _ = self.plan.save(&self.config.plan_file());
                        self.rebuild_with_seen(None);
                    }
                }
                self.rebuild_outline();
                self.restore_selection(anchor);
                self.load_missing_icons(window, cx);
            }
            Err(error) => {
                let failure = match &error {
                    ScanError::Missing(_) => SourceFailure::Missing,
                    ScanError::TimedOut(_) | ScanError::Failed { .. } => SourceFailure::Failed(error.to_string()),
                };
                self.failures.insert(source, failure);
                let reason = error.to_string();
                if self.last_failure_notice.get(&source) != Some(&reason) {
                    self.last_failure_notice.insert(source, reason.clone());
                    self.notice_count += 1;
                    window.push_notification(reason, cx);
                }
            }
        }
        cx.notify();
    }

    /// Whether a background source refresh is currently running.
    #[must_use]
    pub fn is_refreshing(&self) -> bool {
        self.in_flight > 0
    }

    /// The current evaluated board of shortcuts.
    #[must_use]
    pub fn board(&self) -> &Board {
        &self.board
    }

    /// The current flat outline of lines.
    #[must_use]
    pub fn outline(&self) -> &Outline {
        &self.outline
    }

    /// The selected line index in [`Self::outline`], if any.
    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// How many distinct failure notices have been raised (for tests).
    #[must_use]
    pub fn notice_count(&self) -> usize {
        self.notice_count
    }

    /// The heading line currently pinned over the top of the scrolled list, if any.
    #[must_use]
    pub fn sticky(&self) -> Option<usize> {
        let scrolled = f32::from(-self.scroll_handle.offset().y);
        if scrolled <= 0.0 || self.outline.lines.is_empty() {
            return None;
        }
        let top_ix = self.item_offsets.partition_point(|&y| y <= scrolled).saturating_sub(1);
        let heading_ix = self.outline.heading_of(top_ix)?;
        let sticky_kind = match self.outline.lines.get(heading_ix) {
            Some(Line::FreeHeading { .. }) => true,
            Some(Line::App(app)) => !app.collapsed,
            _ => false,
        };
        (sticky_kind && scrolled > self.item_offsets[heading_ix]).then_some(heading_ix)
    }

    /// How many times the outline has been rebuilt (selection moves must not increment this).
    #[must_use]
    pub fn rebuild_count(&self) -> usize {
        self.rebuild_count
    }

    /// The active right-hand pane.
    #[must_use]
    pub fn pane(&self) -> Pane {
        self.pane
    }

    /// The active filter.
    #[must_use]
    pub fn filter(&self) -> &Filter {
        &self.filter
    }

    /// Whether the filter popover is open.
    #[must_use]
    pub fn is_filter_open(&self) -> bool {
        self.overlay == Overlay::Filter
    }

    /// Whether the shortcut details pane is currently open for a shortcut row.
    #[must_use]
    pub fn is_showing_details(&self) -> bool {
        self.pane == Pane::Details
            && self
                .selected
                .and_then(|ix| self.outline.lines.get(ix))
                .is_some_and(|line| matches!(line, Line::Shortcut(_) | Line::NotFound(_)))
    }

    /// The details sections currently displayed for the selected shortcut (empty if details are closed).
    #[must_use]
    pub fn details_sections(&self) -> Vec<details::Section> {
        if !self.is_showing_details() {
            return Vec::new();
        }
        match self.selected.and_then(|ix| self.outline.lines.get(ix)) {
            Some(Line::Shortcut(entry_idx)) => details::sections(&self.board, *entry_idx, &self.catalog.messages),
            _ => Vec::new(),
        }
    }

    /// The currently active debounced query text.
    #[must_use]
    pub fn query_text(&self) -> &str {
        &self.query_text
    }

    /// The virtual list scroll handle.
    #[must_use]
    pub fn scroll_handle(&self) -> &VirtualListScrollHandle {
        &self.scroll_handle
    }

    /// Switches the active filter and rebuilds the outline.
    pub fn set_filter(&mut self, filter: Filter, _window: &mut Window, cx: &mut Context<Self>) {
        self.filter = filter;
        self.rebuild_outline();
        self.selected = self.outline.step(None, 0);
        self.scroll_handle.set_offset(Point::default());
        cx.notify();
    }

    /// Sets pane state directly for tests until Tasks 13 and 16 wire the panes.
    pub fn set_pane_for_test(&mut self, pane: Pane, candidate: Option<Keys>, cx: &mut Context<Self>) {
        self.pane = pane;
        self.move_candidate = candidate;
        cx.notify();
    }

    /// Sets the cached scan timestamp directly for staleness tests.
    pub fn set_scanned_at_for_test(&mut self, scanned_at: Option<SystemTime>) {
        self.snapshot.scanned_at = scanned_at;
    }

    /// Overrides the hide action (defaults to `App::hide`), so headless tests can observe hides.
    pub fn set_on_hide(&mut self, f: impl Fn(&App) + 'static) {
        self.on_hide = Box::new(f);
    }

    /// Toggles collapse for `app` (exposed for UI integration tests).
    pub fn toggle_app_for_test(&mut self, app: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_app(app, window, cx);
    }

    fn selection_anchor(&self) -> Option<Kept> {
        let ix = self.selected?;
        match self.outline.lines.get(ix)? {
            Line::Shortcut(entry_idx) => {
                let s = &self.board.entries()[*entry_idx].shortcut;
                Some(Kept::Shortcut {
                    app: s.app.clone(),
                    name: s.name.clone(),
                    keys: s.keys.clone(),
                })
            }
            Line::App(app) => Some(Kept::App(app.app.clone())),
            Line::NotFound(m) => Some(Kept::NotFound {
                app: m.app.clone(),
                name: m.name.clone(),
                from: m.from.clone(),
            }),
            _ => None,
        }
    }

    fn restore_selection(&mut self, anchor: Option<Kept>) {
        let found =
            anchor.and_then(|a| match a {
                Kept::Shortcut { app, name, keys } => self.outline.lines.iter().position(|line| {
                    matches!(line, Line::Shortcut(idx) if {
                        let s = &self.board.entries()[*idx].shortcut;
                        s.app == app && s.name == name && s.keys == keys
                    })
                }),
                Kept::App(app) => self
                    .outline
                    .lines
                    .iter()
                    .position(|line| matches!(line, Line::App(a) if a.app == app && a.collapsed)),
                Kept::NotFound { app, name, from } => self.outline.lines.iter().position(
                    |line| matches!(line, Line::NotFound(m) if m.app == app && m.name == name && m.from == from),
                ),
            });
        self.selected = found.or_else(|| self.outline.step(None, 0));
    }

    fn is_self_app(app: &RunningApp) -> bool {
        app.bundle.as_deref() == Some(APP_ID) || app.name.eq_ignore_ascii_case("kbx")
    }

    /// Merges the cached sources into a fresh [`Board`], resolving `seen` against the merged shortcuts.
    fn rebuild_with_seen(&mut self, seen: Option<Seen>) {
        let merged = merge(&self.snapshot.sources, &self.catalog.contexts, &self.installed);
        for shortcut in &merged {
            if let Some(bundle) = &shortcut.bundle {
                self.bundles
                    .entry(shortcut.app.clone())
                    .or_insert_with(|| bundle.clone());
            }
        }
        if let Some(seen) = seen {
            let contexts = &self.catalog.contexts;
            if let Some(front) = seen.front.as_ref().filter(|app| !Self::is_self_app(app)) {
                let name = app_of(&merged, contexts, &front.name, front.bundle.as_deref());
                if let Some(bundle) = &front.bundle {
                    self.bundles.insert(name.clone(), bundle.clone());
                }
                self.front = Some(name);
            }
            self.running = seen
                .running
                .into_iter()
                .filter(|app| !Self::is_self_app(app))
                .map(|app| {
                    let name = app_of(&merged, contexts, &app.name, app.bundle.as_deref());
                    if let Some(bundle) = app.bundle {
                        self.bundles.insert(name.clone(), bundle);
                    }
                    name
                })
                .collect();
        }
        self.board = Board::new(merged, self.catalog.contexts.clone(), &self.plan, self.front.as_deref());
    }

    fn load_missing_icons(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let icons_dir = self.config.icons_dir();
        let mut pending = Vec::new();
        for (app, bundle) in &self.bundles {
            if self.catalog.contexts.icons.contains_key(app) {
                continue;
            }
            if self.icons_requested.contains(bundle) {
                continue;
            }
            if mac::is_valid_cached_icon(&icons_dir.join(format!("{bundle}.png"))) {
                continue;
            }
            self.icons_requested.insert(bundle.clone());
            pending.push(bundle.clone());
        }
        if pending.is_empty() {
            return;
        }
        let (tx, mut rx) = mpsc::unbounded::<()>();
        thread::spawn(move || {
            for bundle in pending {
                if mac::icon(&bundle, &icons_dir).is_some() {
                    let _ = tx.unbounded_send(());
                }
            }
        });
        self.icon_task = Some(cx.spawn_in(window, async move |view, cx| {
            while rx.next().await.is_some() {
                let _ = view.update(cx, |_, cx| cx.notify());
            }
        }));
    }

    /// Rebuilds the flat [`Outline`] and precomputed virtual-list row heights and offsets.
    fn rebuild_outline(&mut self) {
        let shortcuts: Vec<Shortcut> = self.board.entries().iter().map(|e| e.shortcut.clone()).collect();
        let missing: Vec<_> = self.plan.missing(&shortcuts).into_iter().cloned().collect();
        self.outline = Outline::new(
            &self.board,
            &self.query,
            &self.filter,
            &self.collapsed,
            &self.running,
            &missing,
        );
        let (sizes, offsets) = Self::measure_lines(&self.outline.lines);
        self.item_sizes = Rc::new(sizes);
        self.item_offsets = offsets;
        self.rebuild_count += 1;
    }

    fn measure_lines(lines: &[Line]) -> (Vec<Size<Pixels>>, Vec<f32>) {
        let d = design();
        let width = pixels(d.components.window.width);
        let mut sizes = Vec::with_capacity(lines.len());
        let mut offsets = Vec::with_capacity(lines.len());
        let mut y = 0.0_f32;
        for line in lines {
            let h = list::line_height(line);
            offsets.push(y);
            sizes.push(size(width, pixels(h)));
            y += h;
        }
        (sizes, offsets)
    }

    fn app_icon(&self, app: &str) -> AppIcon {
        let glyph = self.catalog.contexts.icons.get(app).map(String::as_str);
        let cached: Option<PathBuf> = self
            .bundles
            .get(app)
            .map(|bundle| self.config.icons_dir().join(format!("{bundle}.png")))
            .filter(|path| mac::is_valid_cached_icon(path));
        AppIcon::resolve(cached, glyph)
    }

    fn select(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        self.selected = index;
        if let Some(ix) = index {
            self.scroll_handle.scroll_to_item(ix, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    fn page_rows(&self) -> isize {
        let viewport = f32::from(self.scroll_handle.bounds().size.height);
        let row = design().components.shortcuts.row;
        if viewport <= 0.0 || row <= 0.0 {
            return 10;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "rows visible in a 520 pt window fit in isize"
        )]
        let count = (viewport / row).floor() as isize;
        count.max(1)
    }

    pub(super) fn nav(&mut self, nav: Nav, _window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay != Overlay::None {
            self.step_panel(nav, cx);
            return;
        }
        if self.pane == Pane::Move {
            return;
        }
        let target = match nav {
            Nav::Up => self.outline.step(self.selected, -1),
            Nav::Down => self.outline.step(self.selected, 1),
            Nav::First => self.outline.step(None, 0),
            Nav::Last => self.outline.step(None, -1),
            Nav::PageUp => self.outline.step(self.selected, -self.page_rows()),
            Nav::PageDown => self.outline.step(self.selected, self.page_rows()),
        };
        if target != self.selected {
            self.select(target, cx);
        }
    }

    fn app_of_selected(&self) -> Option<String> {
        let idx = self.selected?;
        match self.outline.lines.get(idx)? {
            Line::App(app) => Some(app.app.clone()),
            Line::Shortcut(entry_idx) => Some(self.board.entries()[*entry_idx].shortcut.app.clone()),
            Line::NotFound(planned) => Some(planned.app.clone()),
            _ => None,
        }
    }

    fn find_app_line(&self, app: &str, collapsed: bool) -> Option<usize> {
        let heading = self
            .outline
            .lines
            .iter()
            .position(|line| matches!(line, Line::App(a) if a.app == app))?;
        if collapsed {
            return Some(heading);
        }
        for (ix, line) in self.outline.lines.iter().enumerate().skip(heading + 1) {
            match line {
                Line::Shortcut(_) => return Some(ix),
                Line::App(_) => break,
                _ => {}
            }
        }
        Some(heading)
    }

    pub(super) fn toggle_app(&mut self, app: &str, _window: &mut Window, cx: &mut Context<Self>) {
        let now_collapsed = if self.collapsed.contains(app) {
            self.collapsed.remove(app);
            false
        } else {
            self.collapsed.insert(app.to_string());
            true
        };
        self.rebuild_outline();
        let next = self
            .find_app_line(app, now_collapsed)
            .or_else(|| self.outline.step(None, 0));
        self.select(next, cx);
    }

    pub(super) fn collapse(&mut self, _: &Collapse, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane == Pane::Move || self.overlay != Overlay::None {
            return;
        }
        if let Some(app) = self.app_of_selected() {
            self.toggle_app(&app, window, cx);
        }
    }

    fn collapse_all(&mut self, _: &CollapseAll, _window: &mut Window, cx: &mut Context<Self>) {
        if self.pane == Pane::Move || self.overlay != Overlay::None {
            return;
        }
        let shown: Vec<(String, bool)> = self
            .outline
            .lines
            .iter()
            .filter_map(|line| match line {
                Line::App(a) => Some((a.app.clone(), a.collapsed)),
                _ => None,
            })
            .collect();
        if shown.is_empty() {
            return;
        }
        let current_app = self.app_of_selected();
        let any_expanded = shown.iter().any(|(_, collapsed)| !*collapsed);
        for (app, _) in shown {
            if any_expanded {
                self.collapsed.insert(app);
            } else {
                self.collapsed.remove(&app);
            }
        }
        self.rebuild_outline();
        let next = current_app
            .as_deref()
            .and_then(|app| self.find_app_line(app, any_expanded))
            .or_else(|| self.outline.step(None, 0));
        self.select(next, cx);
    }

    pub(super) fn enter(&mut self, secondary: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay != Overlay::None || self.pane == Pane::Move {
            return;
        }
        if secondary {
            return;
        }
        let Some(idx) = self.selected else {
            return;
        };
        match self.outline.lines.get(idx).cloned() {
            Some(Line::App(app)) if app.collapsed => self.toggle_app(&app.app, window, cx),
            Some(Line::Shortcut(_) | Line::NotFound(_)) => {
                self.pane = if self.pane == Pane::Details {
                    Pane::None
                } else {
                    Pane::Details
                };
                cx.notify();
            }
            _ => {}
        }
    }

    fn back(&mut self, _: &Back, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane == Pane::Move {
            self.pane = Pane::None;
            self.move_candidate = None;
            cx.notify();
        } else if self.overlay != Overlay::None {
            self.show_overlay(Overlay::None, window, cx);
        } else if self.pane == Pane::Details {
            self.pane = Pane::None;
            cx.notify();
        } else {
            (self.on_hide)(cx);
        }
    }

    fn filter_apps(&self) -> Vec<AppLine> {
        Outline::new(
            &self.board,
            &Query::default(),
            &Filter::All,
            &BTreeSet::new(),
            &self.running,
            &[],
        )
        .lines
        .into_iter()
        .filter_map(|line| match line {
            Line::App(app) => Some(app),
            _ => None,
        })
        .collect()
    }

    fn current_filter_page(&self) -> (PanelPage, Vec<Filter>) {
        let apps = self.filter_apps();
        filter::page_with_icons(&self.board, &apps, &self.filter, &self.catalog.messages, |app| {
            self.app_icon(app)
        })
    }

    fn current_panel_page(&self) -> PanelPage {
        match self.overlay {
            Overlay::Filter => self.current_filter_page().0,
            Overlay::None | Overlay::Actions | Overlay::Themes => PanelPage::default(),
        }
    }

    fn show_overlay(&mut self, overlay: Overlay, window: &mut Window, cx: &mut Context<Self>) {
        self.overlay = overlay;
        self.panel_selected = 0;
        self.panel_scroll.set_offset(Point::default());
        self.panel_query.update(cx, |input, cx| input.set_value("", window, cx));
        match overlay {
            Overlay::None => focus_later(&self.query_input, window, cx),
            Overlay::Themes => {
                let focus = self.panel_focus.clone();
                window.defer(cx, move |window, cx| focus.focus(window, cx));
            }
            Overlay::Filter | Overlay::Actions => focus_later(&self.panel_query, window, cx),
        }
        cx.notify();
    }

    fn open_filter(&mut self, _: &OpenFilter, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane == Pane::Move {
            return;
        }
        let next = if self.overlay == Overlay::Filter {
            Overlay::None
        } else {
            Overlay::Filter
        };
        self.show_overlay(next, window, cx);
    }

    fn on_panel_query_event(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let InputEvent::Change = event {
            self.panel_selected = 0;
            self.panel_scroll.set_offset(Point::default());
            cx.notify();
        }
    }

    fn step_panel(&mut self, nav: Nav, cx: &mut Context<Self>) {
        let page = self.current_panel_page();
        let visible = matches(&page, &self.panel_query.read(cx).value());
        let count = visible.len();
        if count == 0 {
            self.panel_selected = 0;
            return;
        }
        let d = design();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "panel height / row height is a small positive integer"
        )]
        let page_step = ((d.components.panel.max_height / d.components.panel.row).floor() as usize).max(1);
        self.panel_selected = match nav {
            Nav::Up => self.panel_selected.saturating_sub(1),
            Nav::Down => (self.panel_selected + 1).min(count - 1),
            Nav::First => 0,
            Nav::Last => count - 1,
            Nav::PageUp => self.panel_selected.saturating_sub(page_step),
            Nav::PageDown => (self.panel_selected + page_step).min(count - 1),
        };
        scroll_to_visible(&self.panel_scroll, &page, &visible, self.panel_selected);
        cx.notify();
    }

    fn confirm_panel(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay != Overlay::Filter {
            return;
        }
        let (page, filters) = self.current_filter_page();
        let visible = matches(&page, &self.panel_query.read(cx).value());
        let Some(&(section, row)) = visible.get(ix) else {
            return;
        };
        let Some(chosen) = filters.get(flat_index(&page, section, row)).cloned() else {
            return;
        };
        self.set_filter(chosen, window, cx);
        self.show_overlay(Overlay::None, window, cx);
    }

    pub(super) fn filter_popover(&self, trigger: Button, cx: &mut Context<Self>) -> Popover {
        let focus = self.panel_query.read(cx).focus_handle(cx);
        popover(
            "shortcuts-filter-popover",
            Anchor::TopRight,
            self.is_filter_open(),
            &focus,
            trigger,
            move |this: &mut Self, open, window, cx| {
                this.show_overlay(if open { Overlay::Filter } else { Overlay::None }, window, cx);
            },
            cx,
        )
    }

    pub(super) fn remove_selected_move(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.filter != Filter::Status(Status::Planned) {
            return;
        }
        cx.notify();
    }

    fn on_query_input_event(
        &mut self,
        state: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let InputEvent::Change = event {
            trace::typed(cx);
            let text = state.read(cx).value().to_string();
            self.schedule_search(text, window, cx);
        }
    }

    fn schedule_search(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.debounce_task = Some(cx.spawn_in(window, async move |view, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let _ = view.update_in(cx, |this, window, cx| {
                this.apply_query(text, window, cx);
            });
        }));
    }

    fn apply_query(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        if text == self.query_text {
            return;
        }
        self.query_text = text;
        self.query = Query::parse(&self.query_text);
        self.collapsed.clear();
        self.rebuild_outline();
        self.selected = self.outline.step(None, 0);
        self.scroll_handle.set_offset(Point::default());
        trace::searched(window, cx);
        cx.notify();
    }

    /// Empty-list title and body when the list has no lines to draw, else `None`.
    #[must_use]
    pub fn empty_state(&self) -> Option<(String, String)> {
        if !self.outline.lines.is_empty() {
            return None;
        }
        let m = &self.catalog.messages;
        if self.board.entries().is_empty() {
            if self.is_refreshing() {
                return Some((m.empty_reading_title.clone(), String::new()));
            }
            if self.failures.len() == Source::ALL.len() {
                return Some((m.empty_failed_title.clone(), m.empty_failed_text.clone()));
            }
        }
        if self.filter == Filter::Status(Status::Planned) && self.plan.is_empty() {
            return Some((m.empty_plan_title.clone(), m.empty_plan_text.clone()));
        }
        Some((m.empty_no_match_title.clone(), String::new()))
    }
}

impl PanelHost for ShortcutsView {
    fn render_panel(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let page = self.current_panel_page();
        let state = PanelState {
            page: &page,
            selected: self.panel_selected,
            scroll: &self.panel_scroll,
            query: &self.panel_query,
            focus: &self.panel_focus,
            filter: self.is_filter_open(),
        };
        let captures = |field, cx: &mut Context<Self>| {
            capture_nav(field, cx, Self::nav).capture_action(cx.listener(|this, _: &Enter, w, cx| {
                this.confirm_panel(this.panel_selected, w, cx);
                cx.stop_propagation();
            }))
        };
        view_panel("shortcuts-action-panel", &state, captures, Self::confirm_panel, cx)
            .on_action(cx.listener(|this, _: &Confirm, w, cx| {
                this.confirm_panel(this.panel_selected, w, cx);
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|this, event: &Back, w, cx| {
                this.back(event, w, cx);
                cx.stop_propagation();
            }))
            .into_any_element()
    }
}

impl Render for ShortcutsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = v_flex()
            .track_focus(&self.focus)
            .key_context(SHORTCUTS_CONTEXT)
            .on_action(cx.listener(Self::collapse))
            .on_action(cx.listener(Self::collapse_all))
            .on_action(cx.listener(|this, _: &ScreenEnter, w, cx| this.enter(false, w, cx)))
            .on_action(cx.listener(|this, _: &ScreenCmdEnter, w, cx| this.enter(true, w, cx)))
            .on_action(cx.listener(|this, _: &RemoveMove, w, cx| this.remove_selected_move(w, cx)))
            .on_action(cx.listener(|_: &mut Self, _: &MoveShortcut, _, _| {}))
            .on_action(cx.listener(Self::open_filter))
            .on_action(cx.listener(|_: &mut Self, _: &OpenActions, _, _| {}))
            .on_action(cx.listener(|this, _: &Rebuild, w, cx| this.refresh(w, cx)))
            .on_action(cx.listener(Self::back));
        let body = {
            let list = div().flex_1().min_w_0().h_full().child(self.render_list(window, cx));
            let mut split = h_flex().size_full().child(list);
            if self.is_showing_details() {
                match self.selected.and_then(|ix| self.outline.lines.get(ix)) {
                    Some(Line::Shortcut(entry_idx)) => {
                        split = split.child(details::render_pane(&self.board, *entry_idx, &self.catalog.messages));
                    }
                    Some(Line::NotFound(planned)) => {
                        split = split.child(details::render_missing_pane(planned, &self.catalog.messages));
                    }
                    _ => {}
                }
            }
            split
        };
        panel_frame(
            bind_nav(root, cx, Self::nav),
            self.render_header(cx),
            body,
            self.render_footer(cx),
        )
    }
}
