//! 03's empty view: a large icon, a title, and one muted sentence under it.

use gpui_kit::component::v_flex;
use gpui_kit::{App, Hsla, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _, Window, div, svg};

use crate::ui::design::{TextRoleExt as _, design, pt};

/// The empty view.
#[derive(IntoElement, Debug)]
pub struct EmptyView {
    icon: String,
    icon_color: Hsla,
    title: SharedString,
    sentence: SharedString,
}

impl EmptyView {
    /// `icon` (a Lucide name) in `icon_color`, `title`, and `sentence`, which may be empty.
    #[must_use]
    pub fn new(
        icon: &str,
        icon_color: Hsla,
        title: impl Into<SharedString>,
        sentence: impl Into<SharedString>,
    ) -> Self {
        Self {
            icon: icon.to_owned(),
            icon_color,
            title: title.into(),
            sentence: sentence.into(),
        }
    }
}

impl RenderOnce for EmptyView {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = design();
        let (c, s, k) = (&d.colors, &d.spacing.empty, &d.components.empty);
        v_flex()
            .size_full()
            .flex_1()
            .items_center()
            .justify_center()
            .px(pt(s.pad_x))
            .child(
                svg()
                    .path(format!("icons/{}.svg", self.icon))
                    .size(pt(k.icon))
                    .text_color(self.icon_color)
                    .mb(pt(s.icon_gap)),
            )
            .child(
                div()
                    .text_role(&d.typography.roles.empty_title)
                    .text_color(c.text)
                    .mb(pt(s.title_gap))
                    .child(self.title),
            )
            .child(
                div()
                    .max_w(pt(k.text_max_width))
                    .text_center()
                    .text_role(&d.typography.roles.empty_text)
                    .text_color(c.muted)
                    .child(self.sentence),
            )
    }
}
