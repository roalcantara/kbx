//! The shortcuts panel root view: cached shortcuts grouped by app, live search, collapse/expand,
//! sticky app headings, and keyboard navigation.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{VirtualListScrollHandle, WindowExt as _, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, Pixels, Point, Render,
    ScrollStrategy, Size, Subscription, Task, Window, size,
};
use kbx_domain::board::{Board, Status};
use kbx_domain::contexts::app_of;
use kbx_domain::find::Query;
use kbx_domain::keys::Keys;
use kbx_domain::merge::merge;
use kbx_domain::outline::{Filter, Line, Outline};
use kbx_domain::plan::Plan;
use kbx_domain::scan::Snapshot;
use kbx_domain::shortcut::{Shortcut, Source};

mod footer;
mod header;
mod list;

use crate::catalog::Catalog;
use crate::config::Config;
use crate::keys::{
    Back, Collapse, CollapseAll, MoveShortcut, Nav, OpenActions, OpenFilter, Rebuild, RemoveMove, SHORTCUTS_CONTEXT,
    ScreenCmdEnter, ScreenEnter, bind_nav,
};
use crate::mac::RunningApp;
use crate::trace;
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

/// Why one source failed in the most recent refresh (populated in Task 12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceFailure {
    /// The source command or file was missing.
    Missing,
    /// The source failed with a reason.
    Failed(String),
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
    refreshing: bool,
    failures: BTreeMap<Source, SourceFailure>,
    query_input: Entity<InputState>,
    focus: FocusHandle,
    scroll_handle: VirtualListScrollHandle,
    debounce_task: Option<Task<()>>,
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
            .finish_non_exhaustive()
    }
}

impl ShortcutsView {
    /// Opens the shortcuts view on the cached snapshot and saved plan, with `seen` as the active desktop context.
    pub fn new(config: Config, catalog: Catalog, seen: Seen, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = catalog.messages.search_shortcuts.clone();
        let catalog = Rc::new(catalog);
        let snapshot = Snapshot::load(&config.cache_file());
        let (plan, plan_notice) = Plan::load(&config.plan_file());
        if let Some(notice) = plan_notice {
            window.push_notification(notice, cx);
        }

        let query_input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        query_input.update(cx, |input, cx| input.focus(window, cx));
        let input_sub = cx.subscribe_in(&query_input, window, Self::on_query_input_event);

        let installed = BTreeSet::new();
        let mut view = Self {
            config,
            catalog: catalog.clone(),
            snapshot,
            plan,
            installed,
            front: None,
            running: Vec::new(),
            bundles: HashMap::new(),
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
            refreshing: false,
            failures: BTreeMap::new(),
            query_input,
            focus: cx.focus_handle(),
            scroll_handle: VirtualListScrollHandle::new(),
            debounce_task: None,
            _subscriptions: vec![input_sub],
        };
        view.rebuild_with_seen(Some(seen));
        view.rebuild_outline();
        view.selected = view.outline.step(None, 0);
        view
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

    /// Sets loading/failure state directly for tests until Task 12 drives refreshes.
    pub fn set_loading_state_for_test(&mut self, refreshing: bool, failed: BTreeSet<Source>, cx: &mut Context<Self>) {
        self.refreshing = refreshing;
        self.failures = failed.into_iter().map(|s| (s, SourceFailure::Missing)).collect();
        cx.notify();
    }

    /// Sets pane state directly for tests until Tasks 13 and 16 wire the panes.
    pub fn set_pane_for_test(&mut self, pane: Pane, candidate: Option<Keys>, cx: &mut Context<Self>) {
        self.pane = pane;
        self.move_candidate = candidate;
        cx.notify();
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
            self.front = seen.front.as_ref().map(|app| {
                let name = app_of(&merged, contexts, &app.name, app.bundle.as_deref());
                if let Some(bundle) = &app.bundle {
                    self.bundles.insert(name.clone(), bundle.clone());
                }
                name
            });
            self.running = seen
                .running
                .into_iter()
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
            .filter(|path| path.is_file());
        AppIcon::resolve(app, cached, glyph)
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
        if self.pane == Pane::Move || self.overlay != Overlay::None {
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
        // Select the first shortcut under this heading.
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

    fn back(&mut self, _: &Back, _window: &mut Window, cx: &mut Context<Self>) {
        if self.pane == Pane::Move {
            self.pane = Pane::None;
            self.move_candidate = None;
            cx.notify();
        } else if self.overlay != Overlay::None {
            self.overlay = Overlay::None;
            cx.notify();
        } else if self.pane == Pane::Details {
            self.pane = Pane::None;
            cx.notify();
        } else {
            cx.hide();
        }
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
            let _ = view.update(cx, |this, cx| {
                this.apply_query(text, cx);
            });
        }));
    }

    fn apply_query(&mut self, text: String, cx: &mut Context<Self>) {
        if text == self.query_text {
            return;
        }
        self.query_text = text;
        self.query = Query::parse(&self.query_text);
        self.collapsed.clear();
        self.rebuild_outline();
        self.selected = self.outline.step(None, 0);
        self.scroll_handle.set_offset(Point::default());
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
            if self.refreshing {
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
            .on_action(cx.listener(|_: &mut Self, _: &OpenFilter, _, _| {}))
            .on_action(cx.listener(|_: &mut Self, _: &OpenActions, _, _| {}))
            .on_action(cx.listener(|_: &mut Self, _: &Rebuild, _, _| {}))
            .on_action(cx.listener(Self::back));
        panel_frame(
            bind_nav(root, cx, Self::nav),
            self.render_header(cx),
            self.render_list(window, cx),
            self.render_footer(cx),
        )
    }
}
