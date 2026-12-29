//! The one way kbx says "back to X": a left chevron and a name, above a submenu's rows (`‹ Theme`).

use gpui_kit::{Div, ParentElement as _, SharedString, Styled as _, component::h_flex, div, svg};

use crate::ui::design::{TextRoleExt as _, design, pt};

/// `‹ name`.
#[must_use]
pub fn crumb(name: impl Into<SharedString>) -> Div {
    let d = design();
    h_flex()
        .min_w_0()
        .items_center()
        .gap(pt(d.spacing.panel.crumb_gap))
        .text_role(&d.typography.roles.label)
        .text_color(d.colors.faint)
        .child(
            svg()
                .path("icons/chevron-left.svg")
                .size(pt(d.components.panel.crumb_icon))
                .flex_none()
                .text_color(d.colors.faint),
        )
        .child(div().min_w_0().truncate().child(name.into()))
}
