//! The popovers' state: the filter (⌘P), the actions (⌘K) and the themes, and what their rows do.

use std::collections::BTreeSet;

use gpui_kit::base::actions::Confirm;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Enter, InputEvent, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::{
    Anchor, AnyElement, ClipboardItem, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement as _,
    Point, Window,
};
use kbx_domain::find::Query;
use kbx_domain::outline::{AppLine, Filter, Line, Outline};

use super::actions::{self, ActionState, ShortcutAction};
use super::theme::{ThemePicker, ThemeRow};
use super::{Overlay, Pane, ShortcutsView, filter};
use crate::editor;
use crate::keys::{Back, Collapse, CollapseAll, MoveShortcut, Nav, OpenActions, OpenFilter, capture_nav};
use crate::ui::action_panel::{
    PanelHost, PanelPage, PanelSection, PanelState, flat_index, focus_later, matches, popover, scroll_to_visible,
    view_panel,
};
use crate::ui::design::design;
use crate::ui::notice;

impl ShortcutsView {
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

    fn action_state(&self) -> ActionState {
        let line = self.selected.and_then(|ix| self.outline.lines.get(ix));
        let shortcut = match line {
            Some(Line::Shortcut(ix)) => Some(&self.board.entries()[*ix].shortcut),
            _ => None,
        };
        let mut apps = self.outline.lines.iter().filter_map(|line| match line {
            Line::App(app) => Some(app),
            _ => None,
        });
        ActionState {
            shortcut: shortcut.is_some(),
            file: shortcut.is_some_and(|s| s.file.is_some()),
            app: shortcut.is_some(),
            all_collapsed: !self.outline.lines.is_empty() && apps.all(|app| app.collapsed),
            planned: self.plan.moves().len(),
        }
    }

    /// The open overlay's page.
    fn current_panel_page(&self) -> PanelPage {
        match self.overlay {
            Overlay::Filter => self.current_filter_page().0,
            Overlay::Actions => actions::page(&self.action_state(), &self.catalog).0,
            Overlay::Themes => PanelPage {
                crumb: Some(self.catalog.panel.theme.trim_end_matches('…').to_owned()),
                sections: vec![PanelSection {
                    label: None,
                    rows: self.themes.rows.iter().map(ThemeRow::row).collect(),
                }],
                searchable: false,
            },
            Overlay::None => PanelPage::default(),
        }
    }

    /// Makes `overlay` the open one: leaving the themes any way but ↵ restores the theme in use.
    pub(super) fn set_overlay(&mut self, overlay: Overlay, cx: &mut Context<Self>) {
        self.themes.cancel(cx);
        self.overlay = overlay;
        self.panel_selected = 0;
        self.panel_scroll.set_offset(Point::default());
        if overlay == Overlay::Themes {
            self.themes.reload(&self.config);
            self.panel_selected = self.themes.begin();
        }
    }

    /// Opens `overlay` with an empty search and the keyboard; `Overlay::None` gives the keyboard back to the search.
    /// None opens over the move pane.
    pub(super) fn show_overlay(&mut self, overlay: Overlay, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane == Pane::Move && overlay != Overlay::None {
            return;
        }
        self.set_overlay(overlay, cx);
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

    pub(super) fn open_filter(&mut self, _: &OpenFilter, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn open_actions(&mut self, _: &OpenActions, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane == Pane::Move {
            return;
        }
        let next = match self.overlay {
            Overlay::Actions | Overlay::Themes => Overlay::None,
            Overlay::None | Overlay::Filter => Overlay::Actions,
        };
        self.show_overlay(next, window, cx);
    }

    pub(super) fn on_panel_query_event(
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

    pub(super) fn step_panel(&mut self, nav: Nav, cx: &mut Context<Self>) {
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
        if self.overlay == Overlay::Themes
            && let Some(theme) = self.themes.rows.get(self.panel_selected)
        {
            ThemePicker::preview(&self.config, &theme.id, cx);
        }
        cx.notify();
    }

    /// Runs visible row `ix` of the open overlay.
    fn confirm_panel(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let page = self.current_panel_page();
        let visible = matches(&page, &self.panel_query.read(cx).value());
        let Some(row) = visible.get(ix).map(|&(section, row)| flat_index(&page, section, row)) else {
            return;
        };
        match self.overlay {
            Overlay::None => {}
            Overlay::Filter => {
                if let Some(chosen) = self.current_filter_page().1.into_iter().nth(row) {
                    self.set_filter(chosen, window, cx);
                }
                self.show_overlay(Overlay::None, window, cx);
            }
            Overlay::Actions => {
                let action = actions::page(&self.action_state(), &self.catalog).1.get(row).copied();
                self.show_overlay(Overlay::None, window, cx);
                if let Some(action) = action {
                    self.act(action, window, cx);
                }
            }
            Overlay::Themes => self.keep_theme(row, window, cx),
        }
    }

    fn keep_theme(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.themes.rows.get(row).map(|theme| theme.id.clone()) else {
            return;
        };
        match self.themes.keep(&self.config, &self.catalog.messages, &id, cx) {
            Ok(notices) => {
                self.show_overlay(Overlay::None, window, cx);
                for notice in notices {
                    self.notify(notice, window, cx);
                }
            }
            Err(why) => self.notify(why, window, cx),
        }
    }

    /// Runs `action`.
    pub(super) fn act(&mut self, action: ShortcutAction, window: &mut Window, cx: &mut Context<Self>) {
        let shortcut = match self.selected.and_then(|ix| self.outline.lines.get(ix)) {
            Some(Line::Shortcut(ix)) => Some(self.board.entries()[*ix].shortcut.clone()),
            _ => None,
        };
        match (action, shortcut) {
            (ShortcutAction::Details, _) => self.enter(window, cx),
            (ShortcutAction::Move, _) => self.start_move(&MoveShortcut, window, cx),
            (ShortcutAction::CopyKeys, Some(shortcut)) => self.copy(shortcut.keys.pretty(), window, cx),
            (ShortcutAction::CopyName, Some(shortcut)) => self.copy(shortcut.name, window, cx),
            (ShortcutAction::OpenDefinition, Some(shortcut)) => {
                if let Some(notice) = shortcut
                    .file
                    .and_then(|file| editor::open_notice(&self.config, &self.catalog.messages, &file, (None, None), cx))
                {
                    self.notify(notice, window, cx);
                }
            }
            (ShortcutAction::Collapse, _) => self.collapse(&Collapse, window, cx),
            (ShortcutAction::CollapseAll, _) => self.collapse_all(&CollapseAll, window, cx),
            (ShortcutAction::CopyChanges, _) => self.copy_changes(window, cx),
            (ShortcutAction::Refresh, _) => self.refresh(window, cx),
            (ShortcutAction::Theme, _) => self.show_overlay(Overlay::Themes, window, cx),
            (ShortcutAction::Quit, _) => (self.on_quit)(cx),
            (ShortcutAction::CopyKeys | ShortcutAction::CopyName | ShortcutAction::OpenDefinition, None) => {}
        }
    }

    /// Copies the plan's change list, when there is a plan.
    pub(super) fn copy_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.plan.is_empty() {
            return;
        }
        let list = self.plan.change_list(&self.shortcuts(), self.board.contexts());
        self.copy(list, window, cx);
    }

    /// Copies `text` and says so.
    fn copy(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.last_notice = Some(self.catalog.messages.copied.clone());
        window.push_notification(notice::copied(&self.catalog.messages), cx);
    }

    /// Whether the actions popover is open.
    #[must_use]
    pub fn is_actions_open(&self) -> bool {
        self.overlay == Overlay::Actions
    }

    pub(super) fn filter_popover(&self, trigger: Button, cx: &mut Context<Self>) -> Popover {
        let focus = self.panel_query.read(cx).focus_handle(cx);
        popover(
            "shortcuts-filter-popover",
            Anchor::TopRight,
            self.is_filter_open(),
            &focus,
            trigger,
            |this: &mut Self, open, window, cx| {
                this.show_overlay(if open { Overlay::Filter } else { Overlay::None }, window, cx);
            },
            cx,
        )
    }

    /// The actions and the themes, opening upwards above the footer.
    pub(super) fn actions_popover(&self, trigger: Button, cx: &mut Context<Self>) -> Popover {
        // The popover hands the keyboard to what it tracks: the search field, or the panel itself on the themes.
        let focus = if self.overlay == Overlay::Themes {
            self.panel_focus.clone()
        } else {
            self.panel_query.read(cx).focus_handle(cx)
        };
        popover(
            "shortcuts-actions-popover",
            Anchor::BottomRight,
            matches!(self.overlay, Overlay::Actions | Overlay::Themes),
            &focus,
            trigger,
            |this: &mut Self, open, window, cx| {
                this.show_overlay(if open { Overlay::Actions } else { Overlay::None }, window, cx);
            },
            cx,
        )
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
