//! The shortcuts panel footer: left status line (`● Ready • N results`) and right state-dependent keys.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::{AnyElement, Context, IntoElement, ParentElement as _, SharedString, Styled as _};
use kbx_domain::board::Status;
use kbx_domain::outline::{Filter, Line};

use super::{Pane, ShortcutsView, SourceFailure};
use crate::catalog::fill;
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

    fn footer_items(&self) -> Vec<(String, String)> {
        let key_of = |id: &str| {
            self.catalog
                .actions
                .get(id)
                .and_then(|a| a.keys.as_deref())
                .map_or_default(caps)
        };
        let label_of = |id: &str| self.catalog.label(id).to_string();

        if self.pane == Pane::Move {
            let mut items = Vec::new();
            if self.move_candidate.is_some() {
                items.push((label_of("add-to-plan"), caps("enter")));
            }
            items.push((label_of("cancel"), caps("escape")));
            return items;
        }

        if self.filter == Filter::Status(Status::Planned) && !self.outline.lines.is_empty() {
            return vec![
                (label_of("details"), caps("enter")),
                (label_of("copy-change-list"), caps("cmd-enter")),
                (label_of("remove-move"), caps("cmd-backspace")),
            ];
        }

        let on_collapsed_heading = self
            .selected
            .and_then(|ix| self.outline.lines.get(ix))
            .is_some_and(|line| matches!(line, Line::App(a) if a.collapsed));
        if on_collapsed_heading {
            return vec![
                (label_of("expand"), caps("enter")),
                (label_of("expand-all"), key_of("collapse-all")),
            ];
        }

        if self.selected.is_some() {
            vec![
                (label_of("details"), caps("enter")),
                (label_of("move-shortcut"), key_of("move-shortcut")),
                (label_of("collapse"), key_of("collapse")),
                (label_of("actions"), key_of("actions")),
            ]
        } else {
            vec![(label_of("actions"), key_of("actions"))]
        }
    }

    /// The right side of the footer as strings (`"Details ↵"`, …), for tests.
    #[must_use]
    pub fn footer_keys(&self) -> Vec<String> {
        self.footer_items()
            .into_iter()
            .map(|(label, key)| format!("{label} {key}"))
            .collect()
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
        let right: Vec<AnyElement> = self
            .footer_items()
            .into_iter()
            .enumerate()
            .map(|(ix, (label, key))| {
                Button::new(SharedString::from(format!("shortcuts-footer-{ix}")))
                    .custom(plain)
                    .px_0()
                    .child(key_item(label, key))
                    .into_any_element()
            })
            .collect();
        footer(left, right)
    }
}
