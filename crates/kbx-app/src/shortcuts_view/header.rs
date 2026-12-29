//! The shortcuts panel header: magnifier, search input with captured list keys, and the filter pill.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{DeleteToBeginningOfLine, Enter, Input, ToggleCodeActions};
use gpui_kit::{Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _};
use kbx_domain::outline::Filter;

use super::ShortcutsView;
use crate::keys::{Collapse, capture_nav};
use crate::ui::header::{filter_pill, header, lead_icon, plain_button, query_box};
use crate::ui::keycap::caps;
use crate::ui::status_icon::label as status_label;

impl ShortcutsView {
    /// The label currently shown inside the header's filter pill.
    #[must_use]
    pub fn filter_label(&self) -> String {
        match &self.filter {
            Filter::All => self.catalog.messages.all_apps.clone(),
            Filter::Status(status) => status_label(*status, &self.catalog.messages).to_string(),
            Filter::App(app) => app.clone(),
        }
    }

    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let filter_caps = self.catalog.actions["filter"].keys.as_deref().map_or_default(caps);
        let search_wrapper = capture_nav(query_box(), cx, Self::nav)
            .capture_action(cx.listener(|this, e: &Enter, w, cx| {
                this.screen_key(if e.secondary { "cmd-enter" } else { "enter" }, w, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &ToggleCodeActions, w, cx| {
                this.collapse(&Collapse, w, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &DeleteToBeginningOfLine, w, cx| {
                if matches!(this.filter, Filter::Status(kbx_domain::board::Status::Planned)) {
                    this.screen_key("cmd-backspace", w, cx);
                    cx.stop_propagation();
                }
            }));

        let trigger = Button::new("filter-button")
            .custom(plain_button(cx))
            .px_0()
            .child(filter_pill(self.filter_label(), filter_caps));

        header()
            .child(lead_icon("search"))
            .child(search_wrapper.child(Input::new(&self.query_input).cleanable(true).appearance(false).p_0()))
            .child(self.filter_popover(trigger, cx))
    }
}
