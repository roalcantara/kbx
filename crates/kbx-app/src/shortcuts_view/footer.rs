//! The shortcuts panel footer: left status line (`● Ready • N results`) and right state-dependent keys.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::{AnyElement, Context, IntoElement, ParentElement as _, SharedString, Styled as _, Window};
use kbx_domain::board::Status;
use kbx_domain::outline::{Filter, Line};

use super::{Overlay, Pane, ShortcutsView, SourceFailure};
use crate::catalog::fill;
use crate::keys::{Back, Collapse, CollapseAll, MoveShortcut};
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

    /// The state's keys: each one's action id and keycap.
    fn footer_items(&self) -> Vec<(&'static str, String)> {
        let keyed = |id: &'static str| {
            let action = self.catalog.actions.get(id);
            (id, action.and_then(|a| a.keys.as_deref()).map_or_default(caps))
        };

        if self.pane == Pane::Move {
            let mut items = Vec::new();
            if self.moving.as_ref().is_some_and(|moving| moving.keys.is_some()) {
                items.push(("add-to-plan", caps("enter")));
            }
            items.push(("cancel", caps("escape")));
            return items;
        }

        if self.filter == Filter::Status(Status::Planned) && !self.outline.lines.is_empty() {
            return vec![
                ("details", caps("enter")),
                ("copy-change-list", caps("cmd-enter")),
                ("remove-move", caps("cmd-backspace")),
            ];
        }

        let on_collapsed_heading = self
            .selected
            .and_then(|ix| self.outline.lines.get(ix))
            .is_some_and(|line| matches!(line, Line::App(a) if a.collapsed));
        if on_collapsed_heading {
            return vec![("expand", caps("enter")), ("expand-all", keyed("collapse-all").1)];
        }

        if self.selected.is_some() {
            vec![
                ("details", caps("enter")),
                keyed("move-shortcut"),
                keyed("collapse"),
                keyed("actions"),
            ]
        } else {
            vec![keyed("actions")]
        }
    }

    /// The right side of the footer as strings (`"Details ↵"`, …), for tests.
    #[must_use]
    pub fn footer_keys(&self) -> Vec<String> {
        self.footer_items()
            .into_iter()
            .map(|(id, key)| format!("{} {key}", self.catalog.label(id)))
            .collect()
    }

    /// Runs a clicked footer key.
    fn run_footer_key(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            "details" | "expand" => self.enter(false, window, cx),
            "copy-change-list" => self.enter(true, window, cx),
            "move-shortcut" => self.start_move(&MoveShortcut, window, cx),
            "add-to-plan" => self.plan_move(window, cx),
            "remove-move" => self.remove_selected_move(window, cx),
            "collapse" => self.collapse(&Collapse, window, cx),
            "expand-all" => self.collapse_all(&CollapseAll, window, cx),
            "cancel" => self.back(&Back, window, cx),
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
        let has_actions = items.iter().any(|(id, _)| *id == "actions");
        let mut right: Vec<AnyElement> = Vec::new();
        for (ix, (id, key)) in items.into_iter().enumerate() {
            let item = button(ix).child(key_item(self.catalog.label(id).to_owned(), key));
            right.push(if id == "actions" {
                // The popover opens on its trigger's click.
                self.actions_popover(item, cx).into_any_element()
            } else {
                item.on_click(cx.listener(move |this, _, window, cx| this.run_footer_key(id, window, cx)))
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
