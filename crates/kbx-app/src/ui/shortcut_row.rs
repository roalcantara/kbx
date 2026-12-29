//! Shortcut row component (page 22): one 36 pt line with name, faint detail, status icons, and key caps.

use std::rc::Rc;

use gpui_kit::base::Selectable;
use gpui_kit::component::h_flex;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, InteractiveElement as _, InteractiveText, IntoElement, ParentElement as _, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledText, Window, div,
};
use kbx_domain::board::Status;
use kbx_domain::find::Query;
use kbx_domain::keys::{Keys, cap_label};

use crate::catalog::Messages;
use crate::ui::design::{TextRoleExt as _, design, pt};
use crate::ui::status_icon::status_icon;

/// Click callback for a shortcut row.
#[expect(dead_code, reason = "used by shortcuts_view in Task 11")]
type RowClick = Rc<dyn Fn(&mut Window, &mut App)>;

/// Each combination's display caps in macOS order, paired with whether `query` lights that cap.
#[must_use]
#[cfg_attr(not(test), expect(dead_code, reason = "used by shortcuts_view in Task 11"))]
pub fn cap_runs(keys: &Keys, query: &Query) -> Vec<Vec<(String, bool)>> {
    keys.parts()
        .into_iter()
        .map(|chord| {
            chord
                .into_iter()
                .map(|part| {
                    let lit = query.lights(&part);
                    (cap_label(&part), lit)
                })
                .collect()
        })
        .collect()
}

/// Renders one key sequence from precomputed [`cap_runs`]. When `struck` is true, caps are faded
/// and struck through (old keys before a planned move).
#[must_use]
#[expect(dead_code, reason = "used by shortcuts_view in Task 11")]
pub fn caps(runs: &[Vec<(String, bool)>], struck: bool) -> Div {
    let d = design();
    let colors = &d.colors;
    let keycap = &d.components.keycap;

    h_flex()
        .flex_none()
        .items_center()
        .gap(pt(d.spacing.list.gap))
        .children(runs.iter().map(|chord| {
            h_flex()
                .flex_none()
                .items_center()
                .gap(pt(d.spacing.keycap.gap))
                .children(chord.iter().map(|(label, lit)| {
                    let (bg, fg) = if struck {
                        (colors.mantle.opacity(d.components.row.glow_alpha), colors.faint)
                    } else if *lit {
                        (colors.mauve, colors.window)
                    } else {
                        (colors.mantle, colors.muted)
                    };
                    div()
                        .flex_none()
                        .min_w(pt(keycap.width))
                        .h(pt(keycap.height))
                        .px(pt(d.spacing.list.gap))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(pt(d.rounded.chip))
                        .bg(bg)
                        .text_color(fg)
                        .text_role(&d.typography.roles.keycap)
                        .when(struck, gpui_kit::Styled::line_through)
                        .child(label.clone())
                }))
        }))
}

/// One shortcut row in the shortcuts list (page 22).
#[derive(IntoElement)]
#[expect(dead_code, reason = "used by shortcuts_view in Task 11")]
pub struct ShortcutRow {
    id: SharedString,
    name: SharedString,
    detail: Option<SharedString>,
    statuses: Vec<Status>,
    keys: Vec<Vec<(String, bool)>>,
    planned: Option<Vec<Vec<(String, bool)>>>,
    selected: bool,
    messages: Messages,
    on_click: Option<RowClick>,
}

impl std::fmt::Debug for ShortcutRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShortcutRow")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("selected", &self.selected)
            .finish_non_exhaustive()
    }
}

#[expect(dead_code, reason = "used by shortcuts_view in Task 11")]
impl ShortcutRow {
    /// Creates a row for one shortcut.
    #[must_use]
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        keys: Vec<Vec<(String, bool)>>,
        messages: Messages,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            detail: None,
            statuses: Vec::new(),
            keys,
            planned: None,
            selected: false,
            messages,
            on_click: None,
        }
    }

    /// Secondary label (menu path or description), drawn in `faint`.
    #[must_use]
    pub fn detail(mut self, detail: Option<String>) -> Self {
        self.detail = detail.filter(|d| !d.is_empty()).map(Into::into);
        self
    }

    /// Status icons shown before the keycaps.
    #[must_use]
    pub fn statuses(mut self, statuses: Vec<Status>) -> Self {
        self.statuses = statuses;
        self
    }

    /// Planned replacement keys: original `keys` draw struck through, followed by `→` and `planned`.
    #[must_use]
    pub fn planned(mut self, planned: Option<Vec<Vec<(String, bool)>>>) -> Self {
        self.planned = planned;
        self
    }

    /// Callback invoked when the row is clicked.
    #[must_use]
    pub fn on_click(mut self, callback: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(callback));
        self
    }
}

impl Selectable for ShortcutRow {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl RenderOnce for ShortcutRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = design();
        let colors = &d.colors;
        let full_name = self.name.clone();
        let styled = StyledText::new(self.name.clone());
        let layout = styled.layout().clone();
        let name_el = InteractiveText::new("name", styled).tooltip(move |_, window, cx| {
            (layout.text() != full_name.as_ref()).then(|| Tooltip::new(full_name.clone()).build(window, cx))
        });

        let keys_el = match self.planned {
            Some(planned) => h_flex()
                .flex_none()
                .items_center()
                .gap(pt(d.spacing.list.gap))
                .child(caps(&self.keys, true))
                .child(
                    div()
                        .flex_none()
                        .text_role(&d.typography.roles.description)
                        .text_color(colors.faint)
                        .child("→"),
                )
                .child(caps(&planned, false)),
            None => caps(&self.keys, false),
        };

        h_flex()
            .id(self.id)
            .w_full()
            .h(pt(d.components.shortcuts.row))
            .items_center()
            .gap(pt(d.spacing.row.gap))
            .px(pt(d.spacing.row.pad_x))
            .rounded(pt(d.rounded.row))
            .cursor_pointer()
            .role(Role::Label)
            .aria_label(self.name)
            .map(|row| {
                if self.selected {
                    row.bg(colors.selected)
                } else {
                    row.hover(|style| style.bg(colors.hover))
                }
            })
            .when_some(self.on_click, |row, on_click| {
                row.on_click(move |_, window, cx| on_click(window, cx))
            })
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_baseline()
                    .gap(pt(d.spacing.row.tags_gap))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_role(&d.typography.roles.title)
                            .text_color(colors.text)
                            .child(name_el),
                    )
                    .when_some(self.detail, |left, detail| {
                        left.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_role(&d.typography.roles.description)
                                .text_color(colors.faint)
                                .child(detail),
                        )
                    }),
            )
            .children(
                self.statuses
                    .into_iter()
                    .map(|status| status_icon(status, None, &self.messages)),
            )
            .child(keys_el)
    }
}

#[cfg(test)]
mod tests {
    use kbx_domain::find::Query;
    use kbx_domain::keys::Keys;

    use super::*;

    #[test]
    fn caps_follow_macos_order_and_light_matches() {
        let keys = Keys::parse("shift+cmd+k").unwrap();
        let query = Query::parse("cmd");
        assert_eq!(
            cap_runs(&keys, &query),
            vec![vec![
                ("⇧".to_string(), false),
                ("⌘".to_string(), true),
                ("K".to_string(), false),
            ]]
        );
    }
}
