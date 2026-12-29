//! Status icons for shortcuts and app headings: one Lucide glyph and colour per status, with tooltip.

use gpui_kit::component::h_flex;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    Hsla, InteractiveElement as _, IntoElement, ParentElement as _, StatefulInteractiveElement as _, Styled as _, svg,
};
use kbx_domain::board::Status;

use crate::catalog::{Messages, fill};
use crate::ui::design::{TextRoleExt as _, design, pt};

/// The bundled Lucide icon name for `status`.
#[must_use]
pub const fn icon_name(status: Status) -> &'static str {
    match status {
        Status::ClashesHere => "triangle-alert",
        Status::ClashesElsewhere => "layers",
        Status::MayClash => "circle-question-mark",
        Status::Planned => "pencil",
    }
}

/// The design colour token for `status`.
#[must_use]
#[cfg_attr(not(test), expect(dead_code, reason = "used by shortcuts_view in Task 11"))]
pub fn color(status: Status) -> Hsla {
    let c = &design().colors;
    match status {
        Status::ClashesHere => c.red,
        Status::ClashesElsewhere => c.peach,
        Status::MayClash => c.yellow,
        Status::Planned => c.mauve,
    }
}

/// The catalog label for `status`.
#[must_use]
#[cfg_attr(not(test), expect(dead_code, reason = "used by shortcuts_view in Task 11"))]
pub fn label(status: Status, messages: &Messages) -> &str {
    match status {
        Status::ClashesHere => &messages.status_clashes_here,
        Status::ClashesElsewhere => &messages.status_clashes_elsewhere,
        Status::MayClash => &messages.status_may_clash,
        Status::Planned => &messages.status_planned,
    }
}

/// The catalog meaning for `status` (shown in tooltips).
#[must_use]
#[cfg_attr(not(test), expect(dead_code, reason = "used by shortcuts_view in Task 11"))]
pub fn meaning(status: Status, messages: &Messages) -> &str {
    match status {
        Status::ClashesHere => &messages.status_clashes_here_meaning,
        Status::ClashesElsewhere => &messages.status_clashes_elsewhere_meaning,
        Status::MayClash => &messages.status_may_clash_meaning,
        Status::Planned => &messages.status_planned_meaning,
    }
}

/// Renders one status glyph with an optional count and its tooltip.
#[must_use]
#[expect(dead_code, reason = "used by shortcuts_view in Task 11")]
pub fn status_icon(status: Status, count: Option<usize>, messages: &Messages) -> impl IntoElement {
    let d = design();
    let tint = color(status);
    let icon = icon_name(status);
    let name = label(status, messages);
    let desc = meaning(status, messages);
    let tip = match count {
        Some(n) => fill(
            &messages.status_count_tooltip,
            &[("count", &n.to_string()), ("label", name), ("meaning", desc)],
        ),
        None => fill(&messages.status_tooltip, &[("label", name), ("meaning", desc)]),
    };

    let mut el = h_flex()
        .id(icon)
        .flex_none()
        .items_center()
        .gap(pt(d.spacing.chip.link_gap))
        .text_color(tint)
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .child(
            svg()
                .path(format!("icons/{icon}.svg"))
                .size(pt(d.components.shortcuts.status_icon))
                .text_color(tint),
        );

    if let Some(n) = count {
        el = el.text_role(&d.typography.roles.count).child(n.to_string());
    }
    el
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use kbx_domain::board::Status;

    use super::*;
    use crate::assets::has_icon;

    #[test]
    fn every_status_has_its_own_icon() {
        let names: Vec<&str> = Status::ALL.into_iter().map(icon_name).collect();
        let unique: BTreeSet<&str> = names.iter().copied().collect();
        assert_eq!(unique.len(), 4, "statuses must have distinct icons: {names:?}");
        for name in names {
            assert!(has_icon(name), "icon {name} must be bundled");
        }

        let messages = crate::catalog::Catalog::default().messages;
        for status in Status::ALL {
            assert_ne!(label(status, &messages), "");
            assert_ne!(meaning(status, &messages), "");
            let _ = color(status);
        }
    }
}
