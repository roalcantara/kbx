//! The virtualized shortcuts list and sticky app heading overlay.

use gpui_kit::base::Selectable as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_virtual_list};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, svg,
};
use kbx_domain::board::Status;
use kbx_domain::find::Query;
use kbx_domain::keys::Keys;
use kbx_domain::outline::{AppLine, Line};

use super::ShortcutsView;
use crate::catalog::fill;
use crate::ui::app_heading::{AppHeading, heading_band};
use crate::ui::design::{TextRoleExt as _, design, pt};
use crate::ui::empty_view::EmptyView;
use crate::ui::shortcut_row::{ShortcutRow, cap_runs, caps};

/// Height in points of one [`Line`] in the virtual list, which is narrower `beside_pane`.
#[must_use]
pub(super) fn line_height(line: &Line, beside_pane: bool) -> f32 {
    let d = design();
    let s = &d.components.shortcuts;
    match line {
        Line::FreeHeading { .. } => AppHeading::height(false),
        Line::Free(keys) => free_line_height(keys, beside_pane),
        Line::App(app) => AppHeading::height(app.collapsed),
        Line::Group(_) => s.group,
        Line::Shortcut(_) | Line::NotFound(_) => s.row,
    }
}

/// The free keys wrap: as many rows of caps as they need at the list's width.
fn free_line_height(keys: &[Keys], beside_pane: bool) -> f32 {
    let d = design();
    let Some(first) = keys.first() else {
        return d.components.shortcuts.row;
    };
    let share = if beside_pane {
        1. - d.components.split.details
    } else {
        1.
    };
    let room = d.components.window.width * share - 2. * (d.spacing.list.pad + d.spacing.row.pad_x);
    let gap = d.spacing.footer.gap;
    // Every one has the same modifiers, so the same number of caps.
    let caps = first
        .parts()
        .iter()
        .flatten()
        .fold(0., |width, _| width + d.components.keycap.width + d.spacing.keycap.gap)
        - d.spacing.keycap.gap;
    let (mut rows, mut used) = (1., 0.);
    for _ in keys {
        if used > 0. && used + caps > room {
            rows += 1.;
            used = 0.;
        }
        used += caps + gap;
    }
    let row_gap = d.spacing.row.tags_gap;
    rows * (d.components.keycap.height + row_gap) + row_gap
}

impl ShortcutsView {
    fn free_keys_total(&self) -> usize {
        self.outline
            .lines
            .iter()
            .filter_map(|line| match line {
                Line::Free(keys) => Some(keys.len()),
                _ => None,
            })
            .sum()
    }

    fn render_free_heading(&self, app: &str) -> AnyElement {
        let d = design();
        let colors = &d.colors;
        let s = &d.components.shortcuts;
        let m = &self.catalog.messages;
        let mods_pretty = self.query.only_modifiers().map_or_default(|mods| {
            mods.names()
                .into_iter()
                .map(kbx_domain::keys::cap_label)
                .collect::<Vec<_>>()
                .join(" ")
        });
        let note = m.free_note.clone();
        let subtitle = fill(&m.free_keys_with, &[("keys", &mods_pretty), ("app", app)]);

        div()
            .w_full()
            .pt(pt(s.heading_gap_top))
            .pb(pt(s.heading_gap_bottom))
            .child(
                heading_band()
                    .id("free-keys")
                    .bg(colors.badge)
                    .tooltip(move |window, cx| Tooltip::new(note.clone()).build(window, cx))
                    .child(
                        div()
                            .flex_none()
                            .size(pt(s.app_icon))
                            .rounded(pt(d.rounded.tile))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(colors.green.opacity(d.components.tile.alpha))
                            .child(
                                svg()
                                    .path("icons/check.svg")
                                    .size(pt(s.status_icon))
                                    .text_color(colors.green),
                            ),
                    )
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_role(&d.typography.roles.title)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text)
                            .child(m.free_keys.clone()),
                    )
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_role(&d.typography.roles.description)
                            .text_color(colors.muted)
                            .child(subtitle),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex_none()
                            .text_role(&d.typography.roles.count)
                            .text_color(colors.faint)
                            .child(self.free_keys_total().to_string()),
                    ),
            )
            .into_any_element()
    }

    fn render_app_heading(&self, id: SharedString, app: AppLine, selected: bool, cx: &mut Context<Self>) -> AnyElement {
        let icon = self.app_icon(&app.app);
        let app_name = app.app.clone();
        let entity = cx.entity().downgrade();
        AppHeading::new(id, app, icon, self.catalog.messages.clone())
            .selected(selected)
            .on_click(move |window, cx| {
                let _ = entity.update(cx, |this, cx| {
                    if this.moving.is_none() {
                        this.toggle_app(&app_name, window, cx);
                    }
                });
            })
            .into_any_element()
    }

    fn render_line(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let d = design();
        let colors = &d.colors;
        let is_selected = self.selected == Some(ix);

        match &self.outline.lines[ix] {
            Line::FreeHeading { app } => self.render_free_heading(app),
            Line::Free(keys) => {
                if keys.is_empty() {
                    h_flex()
                        .w_full()
                        .h(pt(d.components.shortcuts.row))
                        .items_center()
                        .px(pt(d.spacing.row.pad_x))
                        .text_role(&d.typography.roles.description)
                        .text_color(colors.muted)
                        .child(self.catalog.messages.free_none_left.clone())
                        .into_any_element()
                } else {
                    let empty = Query::default();
                    h_flex()
                        .w_full()
                        .flex_wrap()
                        .items_center()
                        .gap_x(pt(d.spacing.footer.gap))
                        .gap_y(pt(d.spacing.row.tags_gap))
                        .px(pt(d.spacing.row.pad_x))
                        .py(pt(d.spacing.row.tags_gap))
                        .children(keys.iter().map(|k| caps(&cap_runs(k, &empty), false)))
                        .into_any_element()
                }
            }
            Line::App(app) => {
                self.render_app_heading(SharedString::from(format!("app-{ix}")), app.clone(), is_selected, cx)
            }
            Line::Group(name) => h_flex()
                .w_full()
                .h(pt(d.components.shortcuts.group))
                .items_center()
                .px(pt(d.spacing.row.pad_x))
                .pt(pt(d.spacing.list.gap))
                .text_role(&d.typography.roles.section)
                .text_color(colors.faint)
                .child(name.to_uppercase())
                .into_any_element(),
            Line::Shortcut(entry_idx) => {
                let entry = &self.board.entries()[*entry_idx];
                let statuses: Vec<Status> = Status::ALL.into_iter().filter(|s| entry.has(*s)).collect();
                let (base_runs, planned_runs) = match &entry.planned {
                    Some(planned) => (
                        cap_runs(&entry.shortcut.keys, &Query::default()),
                        Some(cap_runs(planned, &self.query)),
                    ),
                    None => (cap_runs(&entry.shortcut.keys, &self.query), None),
                };
                let row = ShortcutRow::new(
                    SharedString::from(format!("shortcut-{entry_idx}")),
                    entry.shortcut.name.clone(),
                    base_runs,
                    self.catalog.messages.clone(),
                )
                .detail(entry.shortcut.detail.clone())
                .statuses(statuses)
                .planned(planned_runs);
                Self::finish_row(row, ix, is_selected, cx)
            }
            Line::NotFound(planned) => {
                let row = ShortcutRow::new(
                    SharedString::from(format!("not-found-{ix}")),
                    planned.name.clone(),
                    cap_runs(&planned.from, &Query::default()),
                    self.catalog.messages.clone(),
                )
                .detail(Some(self.catalog.messages.not_found.clone()))
                .statuses(vec![Status::Planned])
                .planned(Some(cap_runs(&planned.to, &self.query)));
                Self::finish_row(row, ix, is_selected, cx)
            }
        }
    }

    fn finish_row(row: ShortcutRow, ix: usize, is_selected: bool, cx: &mut Context<Self>) -> AnyElement {
        let entity = cx.entity().downgrade();
        row.selected(is_selected)
            .on_click(move |_, cx| {
                let _ = entity.update(cx, |this, cx| {
                    if this.moving.is_none() {
                        this.select(Some(ix), cx);
                    }
                });
            })
            .into_any_element()
    }

    pub(super) fn render_list(&self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let d = design();
        if let Some((title, body)) = self.empty_state() {
            return EmptyView::new("keyboard", d.colors.faint, title, body).into_any_element();
        }

        let sticky = self
            .sticky()
            .and_then(|heading_ix| match &self.outline.lines[heading_ix] {
                Line::App(app) => Some(self.render_app_heading(
                    SharedString::from(format!("sticky-app-{heading_ix}")),
                    app.clone(),
                    false,
                    cx,
                )),
                Line::FreeHeading { app } => Some(self.render_free_heading(app)),
                _ => None,
            });

        let list = v_virtual_list(
            cx.entity(),
            "shortcuts-list",
            self.item_sizes.clone(),
            |view, range, _window, cx| range.map(|ix| view.render_line(ix, cx)).collect::<Vec<_>>(),
        )
        .track_scroll(&self.scroll_handle)
        .px(pt(d.spacing.list.pad))
        .pb(pt(d.spacing.list.pad));

        let mut container = div().relative().size_full().child(list);
        if let Some(overlay) = sticky {
            container = container.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .px(pt(d.spacing.list.pad))
                    .bg(d.colors.window)
                    .child(overlay),
            );
        }
        container.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn free(keys: &str, count: usize) -> Line {
        Line::Free(vec![Keys::parse(keys).unwrap(); count])
    }

    #[test]
    fn collapsed_apps_are_one_gap_apart() {
        let gap = design().components.shortcuts.heading_gap_bottom;
        assert!((AppHeading::height(true) - design().components.shortcuts.heading - gap).abs() < 0.01);
    }

    #[test]
    fn free_keys_are_as_tall_as_their_rows() {
        for (keys, count, beside_pane, want) in [
            ("cmd+a", 5, false, 36.),
            ("shift+cmd+a", 45, false, 148.),
            ("ctrl+opt+shift+cmd+a", 47, false, 232.),
            ("shift+cmd+a", 45, true, 232.),
        ] {
            let height = line_height(&free(keys, count), beside_pane);
            assert!((height - want).abs() < 0.01, "{keys} × {count}: {height}");
        }
    }
}
