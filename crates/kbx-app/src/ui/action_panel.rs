//! D9's action panel (02-actions, 07-filter): sections of 28 pt rows separated by a hairline, a
//! `‹` header on submenus, the search at the bottom. Pure: the page, what the query matches and
//! the selection in, an element out; `search_view/panel.rs` owns the state.

use std::rc::Rc;

use crate::keys::PANEL_CONTEXT;
use crate::tag_images::TagImage;
use crate::ui::app_heading::AppIcon;
use crate::ui::chip::icon_chip;
use crate::ui::crumb::{CrumbSize, crumb};
use crate::ui::design::{TextRoleExt as _, design, pt};
use crate::ui::keycap::{ChipState, keycap};
use crate::ui::status_icon;
use crate::ui::tile::{TileSize, tile};
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, Context, Div, Entity, FocusHandle, Hsla, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Point, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _,
    Window, div, svg,
};
use kbx_domain::board::Status;

/// What leads a row (the filter's rows; the action rows have none).
#[derive(Debug, Clone, PartialEq)]
pub enum RowLead {
    /// A type's mini tile.
    Tile {
        /// The Lucide icon.
        icon: String,
        /// Its accent.
        tint: Hsla,
    },
    /// A tag's image, tinted in its hue when it is a shape.
    Image(TagImage, Hsla),
    /// A tag without an image: `#`.
    Hash,
    /// The Clear All row's ✕.
    Clear,
    /// A theme's accents, as dots.
    Swatch(Vec<Hsla>),
    /// An app's 16 × 16 icon in the shortcuts filter.
    AppIcon(AppIcon),
    /// A shortcut status glyph in the shortcuts filter.
    Status(Status),
}

/// One row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PanelRow {
    /// Its label.
    pub label: String,
    /// Its keycap text, if its action has keys.
    pub caps: Option<String>,
    /// Opens a submenu (`›`).
    pub submenu: bool,
    /// The submenu it comes from, when the root's search found it there.
    pub origin: Option<String>,
    /// Optional right-aligned item count (e.g. shortcut totals in the filter).
    pub count: Option<usize>,
    /// The filter's lead.
    pub lead: Option<RowLead>,
    /// A chosen filter row (✓).
    pub checked: bool,
    /// Drawn in muted text (Clear All).
    pub muted: bool,
}

/// A section: an optional label (drawn upper-case) and its rows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PanelSection {
    /// The label.
    pub label: Option<String>,
    /// The rows.
    pub rows: Vec<PanelRow>,
}

/// A page: the root, a submenu (with its `‹` header) or the filter.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PanelPage {
    /// The submenu's header.
    pub crumb: Option<String>,
    /// The sections, separated by a hairline.
    pub sections: Vec<PanelSection>,
    /// Whether it has a search field (submenus have none).
    pub searchable: bool,
}

/// The rows `query` matches, as (section, row), in order: a case-insensitive substring of the
/// label, or of the origin; every row for an empty query.
#[must_use]
pub fn matches(page: &PanelPage, query: &str) -> Vec<(usize, usize)> {
    let query = query.trim().to_lowercase();
    page.sections
        .iter()
        .enumerate()
        .flat_map(|(s, section)| section.rows.iter().enumerate().map(move |(r, row)| (s, r, row)))
        .filter(|(_, _, row)| {
            query.is_empty()
                || row.label.to_lowercase().contains(&query)
                || row.origin.as_deref().is_some_and(|o| o.to_lowercase().contains(&query))
        })
        .map(|(s, r, _)| (s, r))
        .collect()
}

/// What runs when a row is clicked: its index among the visible rows.
pub type OnRow = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// One child of the panel's scroll container, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PanelChild {
    /// The rule between two sections.
    Hairline,
    /// A section's label.
    Label(usize),
    /// Visible row `ix`, of section `section`, row `row`.
    Row { ix: usize, section: usize, row: usize },
}

/// The scroll container's children for `visible`: the one walk `panel()` draws and `child_index` counts, so the two
/// cannot drift (close-out D1).
fn children(page: &PanelPage, visible: &[(usize, usize)]) -> Vec<PanelChild> {
    let mut out = Vec::new();
    let mut shown_section = None;
    for (ix, &(section, row)) in visible.iter().enumerate() {
        if shown_section != Some(section) {
            if shown_section.is_some() {
                out.push(PanelChild::Hairline);
            }
            if page.sections[section].label.is_some() {
                out.push(PanelChild::Label(section));
            }
            shown_section = Some(section);
        }
        out.push(PanelChild::Row { ix, section, row });
    }
    out
}

/// The scroll container's child index of visible row `ix`, for `ScrollHandle::scroll_to_item`.
#[must_use]
pub fn child_index(page: &PanelPage, visible: &[(usize, usize)], ix: usize) -> usize {
    children(page, visible)
        .iter()
        .position(|child| matches!(child, PanelChild::Row { ix: i, .. } if *i == ix))
        .unwrap_or(0)
}

/// Flat row index of `(section, row)` across `page.sections`.
#[must_use]
pub fn flat_index(page: &PanelPage, section: usize, row: usize) -> usize {
    page.sections[..section].iter().map(|s| s.rows.len()).sum::<usize>() + row
}

/// Scrolls `scroll` so visible row `ix` is in view, resetting to the top for row 0 so its section header shows.
pub fn scroll_to_visible(scroll: &ScrollHandle, page: &PanelPage, visible: &[(usize, usize)], ix: usize) {
    if ix == 0 {
        scroll.set_offset(Point::default());
    } else {
        scroll.scroll_to_item(child_index(page, visible, ix));
    }
}

/// A view that shows the panel in a popover.
pub trait PanelHost: Sized + 'static {
    /// Draws its open page.
    fn render_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement;
}

/// `trigger`, with a view's panel in a popover at `anchor`: `on_open` hears it open and close.
#[must_use]
pub fn popover<V: PanelHost>(
    id: &'static str,
    anchor: Anchor,
    open: bool,
    focus: &FocusHandle,
    trigger: Button,
    on_open: impl Fn(&mut V, bool, &mut Window, &mut Context<V>) + 'static,
    cx: &Context<V>,
) -> Popover {
    let view = cx.entity().downgrade();
    let changed = view.clone();
    Popover::new(id)
        .p_0()
        .rounded(pt(design().rounded.popover))
        .anchor(anchor)
        .open(open)
        .track_focus(focus)
        .on_open_change(move |open, window, cx| {
            let _ = changed.update(cx, |this, cx| on_open(this, *open, window, cx));
        })
        .trigger(trigger)
        .content(move |_, window, cx| match view.upgrade() {
            Some(entity) => entity.update(cx, |this, cx| this.render_panel(window, cx)),
            None => div().into_any_element(),
        })
}

/// Hands the keyboard to `query` once the current event is over.
pub fn focus_later(query: &Entity<InputState>, window: &Window, cx: &mut App) {
    let query = query.clone();
    window.defer(cx, move |window, cx| {
        query.update(cx, |input, cx| input.focus(window, cx));
    });
}

/// What a view keeps for the panel it shows.
#[derive(Debug)]
pub struct PanelState<'a> {
    /// The open page.
    pub page: &'a PanelPage,
    /// The selected visible row.
    pub selected: usize,
    /// The rows' scroll position.
    pub scroll: &'a ScrollHandle,
    /// The search field.
    pub query: &'a Entity<InputState>,
    /// The panel's own focus, for the pages without a search field.
    pub focus: &'a FocusHandle,
    /// The filter is wider than the actions.
    pub filter: bool,
}

/// [`panel`] in a view: `captures` takes the keys the search field would keep, `on_row` runs a clicked row.
pub fn view_panel<V: 'static>(
    id: &'static str,
    state: &PanelState<'_>,
    captures: impl FnOnce(Div, &mut Context<V>) -> Div,
    on_row: impl Fn(&mut V, usize, &mut Window, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> Stateful<Div> {
    let k = &design().components.panel;
    let visible = matches(state.page, &state.query.read(cx).value());
    let view = cx.entity().downgrade();
    let on_row: OnRow = Rc::new(move |ix, window, cx| {
        let _ = view.update(cx, |this, cx| on_row(this, ix, window, cx));
    });
    let search = captures(div(), cx)
        .child(Input::new(state.query).appearance(false).p_0())
        .into_any_element();
    panel(
        state.page,
        &visible,
        state.selected,
        state.scroll,
        Some(search),
        if state.filter { k.filter_width } else { k.width },
        &on_row,
    )
    .id(id)
    .key_context(PANEL_CONTEXT)
    .track_focus(state.focus)
}

/// The panel: `page`'s `visible` rows (from [`matches`]) with `selected` highlighted, `search` (the
/// search field) at the bottom when the page is searchable, `width` points wide.
#[must_use]
pub fn panel(
    page: &PanelPage,
    visible: &[(usize, usize)],
    selected: usize,
    scroll: &ScrollHandle,
    search: Option<AnyElement>,
    width: f32,
    on_row: &OnRow,
) -> Div {
    let d = design();
    let (c, s, k) = (&d.colors, &d.spacing.panel, &d.components.panel);
    let hairline = || div().h(pt(d.components.border.hairline)).bg(c.edge).flex_none();
    let mut list = v_flex()
        .id("panel-rows")
        .track_scroll(scroll)
        .p(pt(s.pad))
        .max_h(pt(k.max_height))
        .overflow_y_scroll();
    for child in children(page, visible) {
        list = match child {
            PanelChild::Hairline => list.child(hairline().mx(pt(s.rule_margin)).my(pt(s.rule_margin))),
            PanelChild::Label(section) => list.child(
                div()
                    .pt(pt(s.section_pad_top))
                    .px(pt(s.section_pad_x))
                    .pb(pt(s.section_pad_bottom))
                    .text_role(&d.typography.roles.section)
                    .text_color(c.faint)
                    .child(page.sections[section].label.clone().unwrap_or_default().to_uppercase()),
            ),
            PanelChild::Row {
                ix,
                section,
                row: row_ix,
            } => list.child(row(&page.sections[section].rows[row_ix], ix, ix == selected, on_row)),
        };
    }
    v_flex()
        .w(pt(width))
        .overflow_hidden()
        .when_some(page.crumb.clone(), |panel, name| {
            panel.child(
                div()
                    .h(pt(k.crumb))
                    .flex()
                    .items_center()
                    .px(pt(s.crumb_pad_x))
                    .border_b(pt(d.components.border.hairline))
                    .border_color(c.edge)
                    .child(crumb(name, false, CrumbSize::Panel)),
            )
        })
        .child(list)
        .when_some(search.filter(|_| page.searchable), |panel, search| {
            panel.child(
                h_flex()
                    .h(pt(k.search))
                    .flex_none()
                    .items_center()
                    .gap(pt(s.search_gap))
                    .px(pt(s.search_pad_x))
                    .border_t(pt(d.components.border.hairline))
                    .border_color(c.edge)
                    .text_role(&d.typography.roles.description)
                    .text_color(c.text)
                    .child(
                        svg()
                            .path("icons/search.svg")
                            .size(pt(k.search_icon))
                            .text_color(c.faint),
                    )
                    .child(div().flex_1().min_w_0().child(search)),
            )
        })
}

/// What leads row `ix`: its tile, image, swatch, app icon or status.
fn row_lead(lead: RowLead, ix: usize) -> AnyElement {
    let d = design();
    let (c, s, k) = (&d.colors, &d.spacing.panel, &d.components.panel);
    match lead {
        RowLead::Tile { icon, tint } => tile(&icon, tint, TileSize::Mini).into_any_element(),
        RowLead::Image(image, hue) => icon_chip(
            SharedString::from(format!("filter-tag-{ix}")),
            &image,
            hue,
            ChipState::Rest,
            String::new(),
        )
        .size(pt(d.components.tile.mini))
        .into_any_element(),
        RowLead::Hash => div()
            .w(pt(d.components.tile.mini))
            .flex()
            .justify_center()
            .text_color(c.faint)
            .child("#")
            .into_any_element(),
        RowLead::Clear => div()
            .w(pt(d.components.tile.mini))
            .flex()
            .justify_center()
            .child(
                svg()
                    .path("icons/x.svg")
                    .size(pt(d.components.tile.mini_icon))
                    .text_color(c.faint),
            )
            .into_any_element(),
        RowLead::Swatch(colors) => h_flex()
            .flex_none()
            .gap(pt(s.swatch_gap))
            .children(
                colors
                    .into_iter()
                    .map(|color| div().size(pt(k.swatch)).rounded_full().bg(color)),
            )
            .into_any_element(),
        RowLead::AppIcon(icon) => icon.into_element(d.components.tile.mini, d.components.tile.mini_icon),
        RowLead::Status(status) => div()
            .w(pt(d.components.tile.mini))
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path(format!("icons/{}.svg", status_icon::icon_name(status)))
                    .size(pt(d.components.shortcuts.status_icon))
                    .text_color(status_icon::color(status)),
            )
            .into_any_element(),
    }
}

fn row(row: &PanelRow, ix: usize, selected: bool, on_row: &OnRow) -> impl gpui_kit::IntoElement {
    let d = design();
    let (c, s, k) = (&d.colors, &d.spacing.panel, &d.components.panel);
    let on_row = on_row.clone();
    let lead = row.lead.clone().map(|lead| row_lead(lead, ix));
    let caps = row
        .caps
        .clone()
        .or_else(|| selected.then(|| crate::ui::keycap::caps("enter")));
    h_flex()
        .id(SharedString::from(format!("panel-row-{ix}")))
        .h(pt(k.row))
        .flex_none()
        .items_center()
        .gap(pt(s.row_gap))
        .px(pt(s.row_pad_x))
        .rounded(pt(d.rounded.row))
        .text_role(&d.typography.roles.label)
        .text_color(if row.muted { c.muted } else { c.text })
        .when(selected, |r| r.bg(c.selected))
        .when(!selected, |el| el.hover(|style| style.bg(c.hover)))
        .on_click(move |_, window, cx| on_row(ix, window, cx))
        .children(lead)
        .child(div().flex_1().min_w_0().truncate().child(row.label.clone()))
        .when_some(row.origin.clone(), |r, origin| {
            r.child(div().text_color(c.faint).child(origin))
        })
        .when_some(row.count, |r, n| {
            r.child(
                div()
                    .flex_none()
                    .text_role(&d.typography.roles.count)
                    .text_color(c.faint)
                    .child(n.to_string()),
            )
        })
        .when(row.checked, |r| {
            r.child(svg().path("icons/check.svg").size(pt(k.check)).text_color(c.green))
        })
        .map(|r| {
            if row.submenu {
                r.child(
                    svg()
                        .path("icons/chevron-right.svg")
                        .size(pt(k.chevron))
                        .text_color(c.faint),
                )
            } else if let Some(caps) = caps {
                r.child(keycap(caps, ChipState::of(selected)))
            } else {
                r
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(label: &str) -> PanelRow {
        PanelRow {
            label: label.into(),
            ..PanelRow::default()
        }
    }

    #[test]
    fn matches_labels_and_origins_case_insensitively() {
        let page = PanelPage {
            crumb: None,
            searchable: true,
            sections: vec![
                PanelSection {
                    label: None,
                    rows: vec![row("Details"), row("Copy")],
                },
                PanelSection {
                    label: Some("Copy".into()),
                    rows: vec![PanelRow {
                        origin: Some("More".into()),
                        ..row("Path")
                    }],
                },
            ],
        };
        assert_eq!(matches(&page, ""), [(0, 0), (0, 1), (1, 0)]);
        assert_eq!(matches(&page, "pa"), [(1, 0)]);
        assert_eq!(matches(&page, "MORE"), [(1, 0)]);
        assert_eq!(matches(&page, "zz"), [] as [(usize, usize); 0]);
    }

    #[test]
    fn counts_the_labels_and_hairlines_above_a_row() {
        let page = PanelPage {
            sections: vec![
                PanelSection {
                    label: Some("Types".into()),
                    rows: vec![PanelRow::default(); 2],
                },
                PanelSection {
                    label: Some("Tags".into()),
                    rows: vec![PanelRow::default(); 2],
                },
            ],
            ..Default::default()
        };
        let visible = [(0, 0), (0, 1), (1, 0), (1, 1)];
        // Types label, row 0, row 1, hairline, Tags label, row 2, row 3
        assert_eq!(child_index(&page, &visible, 0), 1);
        assert_eq!(child_index(&page, &visible, 1), 2);
        assert_eq!(child_index(&page, &visible, 2), 5);
        assert_eq!(child_index(&page, &visible, 3), 6);
    }
}
