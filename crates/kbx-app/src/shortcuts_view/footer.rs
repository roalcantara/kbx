//! The shortcuts panel footer: left status line (`● Ready • N results`) and right state-dependent keys.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::{AnyElement, Context, IntoElement, ParentElement as _, SharedString, Styled as _, Window};
use kbx_domain::board::Status;
use kbx_domain::outline::{Filter, Line};

use super::actions::ShortcutAction;
use super::{Overlay, Pane, ShortcutsView, SourceFailure};
use crate::catalog::{SCREEN_KEYS, Screen, fill};
use crate::keys::{Back, CollapseAll, MoveShortcut, OpenActions, OpenFilter};
use crate::ui::footer::{Dot, footer, key_item, status};
use crate::ui::header::plain_button;
use crate::ui::keycap::caps;

impl ShortcutsView {
    /// The left side of the footer as plain text (`"Ready • 42 results"`).
    #[must_use]
    pub fn status_text(&self) -> String {
        let (word, count) = self.status_parts();
        format!("{word} • {count}")
    }

    fn status_parts(&self) -> (String, String) {
        let m = &self.catalog.messages;
        let word = if self.is_refreshing() {
            m.refreshing_status.clone()
        } else if self.failures.len() == 1
            && let Some((source, kind)) = self.failures.iter().next()
        {
            let template = match kind {
                SourceFailure::Missing => &m.source_missing,
                SourceFailure::Failed(_) => &m.source_failed,
            };
            fill(template, &[("source", source.label())])
        } else if self.failures.len() > 1 {
            fill(&m.sources_failed, &[("count", &self.failures.len().to_string())])
        } else {
            m.ready.clone()
        };
        let n = self.outline.results;
        let count = if n == 1 {
            m.one_result.clone()
        } else {
            fill(&m.results, &[("count", &n.to_string())])
        };
        (word, count)
    }

    /// The screen whose keys apply; `None` while no line is selected.
    fn screen(&self) -> Option<Screen> {
        if self.pane == Pane::Move {
            Some(Screen::Move)
        } else if self.filter == Filter::Status(Status::Planned) {
            Some(Screen::Planned)
        } else {
            match self.outline.lines.get(self.selected?)? {
                Line::App(app) if app.collapsed => Some(Screen::Heading),
                _ => Some(Screen::Shortcuts),
            }
        }
    }

    /// Runs what the catalog maps `key` to on this screen. Nothing while a panel is open: it takes the keys itself.
    pub(super) fn screen_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay != Overlay::None {
            return;
        }
        if let Some(id) = self.screen().and_then(|s| self.catalog.screen(s).get(key)).cloned() {
            self.run_action(&id, window, cx);
        }
    }

    /// The state's keys: each one's action id and keycap, the screen's own first.
    fn footer_items(&self) -> Vec<(String, String)> {
        let keyed = |id: &str| {
            let action = self.catalog.actions.get(id);
            (
                id.to_owned(),
                action.and_then(|a| a.keys.as_deref()).map_or_default(caps),
            )
        };
        let Some(screen) = self.screen().filter(|_| !self.outline.lines.is_empty()) else {
            return vec![keyed("actions")];
        };
        let has_keys = self.moving.as_ref().is_some_and(|moving| moving.keys.is_some());
        let own = self.catalog.screen(screen);
        let mut items: Vec<(String, String)> = SCREEN_KEYS
            .iter()
            .filter_map(|key| Some((own.get(*key)?.clone(), caps(key))))
            .filter(|(id, _)| id != "add-to-plan" || has_keys)
            .collect();
        // ← and → are the text cursor's while the search has text, so the footer does not offer them then.
        let works = |id: &str| self.query_text.is_empty() || !self.is_cursor_key(id);
        match screen {
            Screen::Shortcuts => items.extend(
                ["move-shortcut", "collapse", "actions"]
                    .into_iter()
                    .filter(|id| works(id))
                    .map(keyed),
            ),
            Screen::Heading => {
                for item in &mut items {
                    if item.0 == "expand" && works("expand") {
                        *item = keyed("expand");
                    }
                }
                items.push(("expand-all".to_owned(), keyed("collapse-all").1));
            }
            Screen::Planned | Screen::Move => {}
        }
        items
    }

    /// The right side of the footer as strings (`"Details ↵"`, …), for tests.
    #[must_use]
    pub fn footer_keys(&self) -> Vec<String> {
        self.footer_items()
            .into_iter()
            .map(|(id, key)| format!("{} {key}", self.catalog.label(&id)))
            .collect()
    }

    /// Runs the catalog's action `id`: a screen's key, or a clicked footer key.
    fn run_action(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            "details" | "expand" => self.enter(window, cx),
            "actions" => self.open_actions(&OpenActions, window, cx),
            "filter" => self.open_filter(&OpenFilter, window, cx),
            "refresh" => self.refresh(window, cx),
            "collapse" => self.fold(true, window, cx),
            "collapse-all" | "expand-all" => self.collapse_all(&CollapseAll, window, cx),
            "move-shortcut" => self.start_move(&MoveShortcut, window, cx),
            "copy-change-list" => self.copy_changes(window, cx),
            "copy-keys" => self.act(ShortcutAction::CopyKeys, window, cx),
            "copy-name" => self.act(ShortcutAction::CopyName, window, cx),
            "open-definition" => self.act(ShortcutAction::OpenDefinition, window, cx),
            "add-to-plan" => self.plan_move(window, cx),
            "remove-move" => self.remove_selected_move(window, cx),
            "cancel" => self.back(&Back, window, cx),
            "quit" => (self.on_quit)(cx),
            _ => {}
        }
    }

    pub(super) fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (word, count) = self.status_parts();
        let dot = if self.is_refreshing() {
            Dot::Busy
        } else if !self.failures.is_empty() {
            if self.board.entries().is_empty() {
                Dot::Off
            } else {
                Dot::Busy
            }
        } else {
            Dot::Ready
        };
        let left = status(dot, word, Some(count));
        let plain = plain_button(cx);
        let button = |ix: usize| {
            Button::new(SharedString::from(format!("shortcuts-footer-{ix}")))
                .custom(plain)
                .px_0()
        };
        let items = self.footer_items();
        let has_actions = items.iter().any(|(id, _)| id == "actions");
        let mut right: Vec<AnyElement> = Vec::new();
        for (ix, (id, key)) in items.into_iter().enumerate() {
            let item = button(ix).child(key_item(self.catalog.label(&id).to_owned(), key));
            right.push(if id == "actions" {
                // The popover opens on its trigger's click.
                self.actions_popover(item, cx).into_any_element()
            } else {
                item.on_click(cx.listener(move |this, _, window, cx| this.run_action(&id, window, cx)))
                    .into_any_element()
            });
        }
        // Where the footer does not name Actions, ⌘K still opens it: from an empty trigger, there only meanwhile.
        if !has_actions && matches!(self.overlay, Overlay::Actions | Overlay::Themes) {
            right.push(self.actions_popover(button(right.len()), cx).into_any_element());
        }
        footer(left, right)
    }
}
