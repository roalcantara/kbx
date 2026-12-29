//! App heading band for the shortcuts list (page 22): chevron, app icon, name, presence, status totals, and count.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::base::Selectable;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, div, img, svg,
};
use kbx_domain::board::Status;
use kbx_domain::outline::{AppLine, Presence};

use crate::catalog::Messages;
use crate::ui::design::{TextRoleExt as _, design, pt};
use crate::ui::status_icon::status_icon;

/// Click callback for an app heading.
#[expect(dead_code, reason = "used by shortcuts_view in Task 11")]
type HeadingClick = Rc<dyn Fn(&mut Window, &mut App)>;

/// How an app's 20 × 20 icon is drawn in headings and the filter list.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(dead_code, reason = "used by shortcuts_view in Task 11")]
pub enum AppIcon {
    /// Cached PNG rendered from the macOS `.app` bundle.
    Image(PathBuf),
    /// Bundled Lucide icon on a mauve tile (e.g. zsh, neovim, fn layer, macOS, Raycast).
    Glyph(String),
    /// Fallback first-letter tile when no app icon is cached.
    Initial(String),
}

impl AppIcon {
    /// Builds an [`AppIcon`] from a cached PNG path, a catalog glyph name, or the app's initial.
    #[must_use]
    #[expect(dead_code, reason = "used by shortcuts_view in Task 11")]
    pub fn resolve(app: &str, cached: Option<PathBuf>, glyph: Option<&str>) -> Self {
        if let Some(icon) = glyph {
            return Self::Glyph(icon.to_string());
        }
        if let Some(path) = cached {
            return Self::Image(path);
        }
        Self::Initial(initial_of(app))
    }

    /// Draws the icon in a `box_size` square, with a Lucide glyph of `glyph_size`.
    #[must_use]
    #[expect(dead_code, reason = "used by shortcuts_view in Task 11")]
    pub fn into_element(self, app_name: &str, box_size: f32, glyph_size: f32) -> AnyElement {
        let d = design();
        let fallback_letter = initial_of(app_name);
        match self {
            Self::Image(path) => img(path)
                .flex_none()
                .size(pt(box_size))
                .rounded(pt(d.rounded.tile))
                .with_fallback(move || initial_tile(&fallback_letter, box_size).into_any_element())
                .into_any_element(),
            Self::Glyph(icon) => div()
                .flex_none()
                .size(pt(box_size))
                .rounded(pt(d.rounded.tile))
                .flex()
                .items_center()
                .justify_center()
                .bg(d.colors.mauve.opacity(d.components.tile.alpha))
                .child(
                    svg()
                        .path(format!("icons/{icon}.svg"))
                        .size(pt(glyph_size))
                        .text_color(d.colors.mauve),
                )
                .into_any_element(),
            Self::Initial(letter) => initial_tile(&letter, box_size).into_any_element(),
        }
    }
}

#[expect(dead_code, reason = "used by shortcuts_view in Task 11")]
fn initial_of(app: &str) -> String {
    app.chars()
        .next()
        .map_or_else(String::new, |ch| ch.to_uppercase().collect())
}

#[expect(dead_code, reason = "used by shortcuts_view in Task 11")]
fn initial_tile(letter: &str, size: f32) -> impl IntoElement {
    let d = design();
    div()
        .flex_none()
        .size(pt(size))
        .rounded(pt(d.rounded.tile))
        .flex()
        .items_center()
        .justify_center()
        .bg(d.colors.blue.opacity(d.components.tile.alpha))
        .text_color(d.colors.blue)
        .text_role(&d.typography.roles.chip)
        .child(letter.to_string())
}

/// One app heading band in the shortcuts list.
#[derive(IntoElement)]
#[expect(dead_code, reason = "used by shortcuts_view in Task 11")]
pub struct AppHeading {
    id: SharedString,
    line: AppLine,
    icon: AppIcon,
    selected: bool,
    messages: Messages,
    on_click: Option<HeadingClick>,
}

impl std::fmt::Debug for AppHeading {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppHeading")
            .field("id", &self.id)
            .field("app", &self.line.app)
            .field("collapsed", &self.line.collapsed)
            .field("selected", &self.selected)
            .finish_non_exhaustive()
    }
}

#[expect(dead_code, reason = "used by shortcuts_view in Task 11")]
impl AppHeading {
    /// Creates a heading for `line` with `icon`.
    #[must_use]
    pub fn new(id: impl Into<SharedString>, line: AppLine, icon: AppIcon, messages: Messages) -> Self {
        Self {
            id: id.into(),
            line,
            icon,
            selected: false,
            messages,
            on_click: None,
        }
    }

    /// Callback invoked when the heading is clicked (toggles collapse).
    #[must_use]
    pub fn on_click(mut self, callback: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(callback));
        self
    }

    /// Total outer height in points, including top and bottom spacing, matching [`RenderOnce::render`].
    #[must_use]
    pub fn height(collapsed: bool) -> f32 {
        let s = &design().components.shortcuts;
        if collapsed {
            s.heading + s.heading_gap_bottom * 2.
        } else {
            s.heading + s.heading_gap_top + s.heading_gap_bottom
        }
    }
}

impl Selectable for AppHeading {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl RenderOnce for AppHeading {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = design();
        let colors = &d.colors;
        let s = &d.components.shortcuts;
        let collapsed = self.line.collapsed;
        let (pad_top, pad_bottom) = if collapsed {
            (s.heading_gap_bottom, s.heading_gap_bottom)
        } else {
            (s.heading_gap_top, s.heading_gap_bottom)
        };
        let chevron = if collapsed {
            "icons/chevron-right.svg"
        } else {
            "icons/chevron-down.svg"
        };
        let presence = match self.line.presence {
            Presence::InFront => Some(self.messages.presence_in_front.clone()),
            Presence::ActiveNow => Some(self.messages.presence_active_now.clone()),
            Presence::Running | Presence::NotRunning => None,
        };
        let icon_el = self
            .icon
            .into_element(&self.line.app, s.app_icon, d.components.tile.small_icon);
        let totals: Vec<(Status, usize)> = Status::ALL
            .into_iter()
            .enumerate()
            .filter_map(|(slot, status)| (self.line.totals[slot] > 0).then_some((status, self.line.totals[slot])))
            .collect();

        div()
            .id(self.id)
            .w_full()
            .pt(pt(pad_top))
            .pb(pt(pad_bottom))
            .role(Role::Label)
            .aria_label(self.line.app.clone())
            .child(
                h_flex()
                    .id("band")
                    .w_full()
                    .h(pt(s.heading))
                    .items_center()
                    .gap(pt(d.spacing.pill.gap))
                    .px(pt(d.spacing.row.pad_x))
                    .rounded(pt(d.rounded.row))
                    .cursor_pointer()
                    .map(|band| {
                        if self.selected {
                            band.bg(colors.selected)
                        } else {
                            band.bg(colors.badge).hover(|style| style.bg(colors.hover))
                        }
                    })
                    .when_some(self.on_click, |band, on_click| {
                        band.on_click(move |_, window, cx| on_click(window, cx))
                    })
                    .child(svg().path(chevron).size(pt(s.chevron)).text_color(colors.faint))
                    .child(icon_el)
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_role(&d.typography.roles.title)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text)
                            .child(self.line.app),
                    )
                    .when_some(presence, |band, text| {
                        band.child(
                            div()
                                .whitespace_nowrap()
                                .text_role(&d.typography.roles.description)
                                .text_color(colors.muted)
                                .child(text),
                        )
                    })
                    .child(div().flex_1())
                    .when(!totals.is_empty(), |band| {
                        band.child(
                            h_flex()
                                .flex_none()
                                .items_center()
                                .gap(pt(d.spacing.row.trailing_gap))
                                .children(
                                    totals
                                        .into_iter()
                                        .map(|(status, n)| status_icon(status, Some(n), &self.messages)),
                                ),
                        )
                    })
                    .child(
                        div()
                            .flex_none()
                            .text_role(&d.typography.roles.count)
                            .text_color(colors.faint)
                            .child(self.line.count.to_string()),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use crate::assets::has_icon;

    #[test]
    fn chevron_icons_are_bundled() {
        assert!(has_icon("chevron-down"));
        assert!(has_icon("chevron-right"));
    }
}
