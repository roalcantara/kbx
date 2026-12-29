//! The design tokens: DESIGN.md's front matter, parsed once at start into typed values. The only
//! place a token becomes a GPUI length or colour.

use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{BoxShadow, FontFeatures, FontWeight, Hsla, Pixels, Rems, Styled, point, px, rems};
use serde::Deserialize;

use crate::presentation::Hue;

/// DESIGN.md, compiled in.
const DESIGN_MD: &str = include_str!("../../../../DESIGN.md");

/// Points per rem: GPUI Kit's base font size, which kbx keeps at its default.
pub const POINTS_PER_REM: f32 = 16.;

/// `points` as rems, so every size follows the base font (R9).
#[must_use]
pub fn pt(points: f32) -> Rems {
    rems(points / POINTS_PER_REM)
}

/// `points` as GPUI pixels, for the few APIs that take pixels (shadows, window frames, notice
/// margins). One point is one pixel at the base font size.
#[must_use]
pub fn pixels(points: f32) -> Pixels {
    px(points)
}

/// A glow around an element: `color` at `alpha`, blurred `blur` points (the selection bar, the
/// ready dot).
#[must_use]
pub fn glow(color: Hsla, blur: f32, alpha: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: color.opacity(alpha),
        offset: point(px(0.), px(0.)),
        blur_radius: px(blur),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// Why the front matter could not be read.
#[derive(Debug, thiserror::Error)]
pub enum DesignError {
    /// DESIGN.md does not start with a `---` block.
    #[error("DESIGN.md has no front matter")]
    NoFrontMatter,
    /// The block is not YAML.
    #[error("DESIGN.md's front matter is not YAML: {0}")]
    Yaml(String),
    /// The block does not have the expected tokens.
    #[error("DESIGN.md's front matter: {0}")]
    Shape(String),
}

/// The tokens: DESIGN.md's front matter, parsed once, with the active theme's colours, which a theme change replaces.
#[expect(
    clippy::expect_used,
    reason = "the compiled-in front matter is checked by a unit test"
)]
static DESIGN: LazyLock<RwLock<Arc<Design>>> =
    LazyLock::new(|| RwLock::new(Arc::new(parse(DESIGN_MD).expect("DESIGN.md's front matter is valid"))));

/// The tokens, as they are now. The front matter is compiled in and a test parses it, so a failure here is a broken
/// build, not a user's mistake.
#[must_use]
pub fn design() -> Arc<Design> {
    DESIGN.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Replaces the colours every view reads from now on: a theme change.
pub fn set_colors(colors: Colors) {
    let mut guard = DESIGN.write().unwrap_or_else(PoisonError::into_inner);
    let mut next = (**guard).clone();
    next.colors = colors;
    *guard = Arc::new(next);
}

/// kbx's colours: what the views draw before a theme is set.
fn native_colors() -> Colors {
    crate::theme::folder::native().colors()
}

/// `#RRGGBB` or `#RRGGBBAA` as a colour.
#[cfg(test)]
#[must_use]
pub fn hex(text: &str) -> Option<Hsla> {
    let digits = text.strip_prefix('#')?;
    let value = u32::from_str_radix(digits, 16).ok()?;
    match digits.len() {
        6 => Some(gpui_kit::rgb(value).into()),
        8 => Some(gpui_kit::rgba(value).into()),
        _ => None,
    }
}

/// The colour roles (DESIGN.md, Color Palette & Roles), from the active theme.
#[derive(Debug, Clone)]
pub struct Colors {
    pub window: Hsla,
    pub mantle: Hsla,

    pub crust: Hsla,
    pub selected: Hsla,
    pub hover: Hsla,
    pub badge: Hsla,

    pub code: Hsla,
    pub edge: Hsla,
    pub ring: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub mauve: Hsla,
    pub blue: Hsla,
    pub green: Hsla,
    pub peach: Hsla,
    pub pink: Hsla,
    pub yellow: Hsla,
    pub red: Hsla,
}

impl Colors {
    /// A tag hue's colour: the tag hash's seven hues in Catppuccin's names.
    #[must_use]
    pub fn hue(&self, hue: Hue) -> Hsla {
        match hue {
            Hue::Blue => self.blue,
            Hue::Orange => self.peach,
            Hue::Green => self.green,
            Hue::Purple => self.mauve,
            Hue::Magenta => self.pink,
            Hue::Yellow => self.yellow,
            Hue::Red => self.red,
        }
    }

    /// An accent by its token name (the catalog's `tint`): `mauve`, `blue`, `green`, `peach`,
    /// `pink`, `yellow` or `red`.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<Hsla> {
        Some(match name {
            "mauve" => self.mauve,
            "blue" => self.blue,
            "green" => self.green,
            "peach" => self.peach,
            "pink" => self.pink,
            "yellow" => self.yellow,
            "red" => self.red,
            _ => return None,
        })
    }
}

/// Which bundled family a role uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    /// Inter.
    Ui,
    /// `JetBrains` Mono.
    Mono,
}

/// One type role.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextRole {
    /// The family.
    pub family: Family,
    /// The size, in points.
    pub size: f32,
    /// The weight, 100–900.
    pub weight: f32,
    /// The line height, in points; the family's own when absent.
    pub line_height: Option<f32>,
    /// Italic.
    #[serde(default)]
    pub italic: bool,
}

/// The type roles (DESIGN.md, Typography Rules).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roles {
    pub search: TextRole,
    pub title: TextRole,
    pub description: TextRole,
    pub label: TextRole,
    pub section: TextRole,
    pub footer: TextRole,
    pub chip: TextRole,
    pub count: TextRole,
    pub keycap: TextRole,
    pub heading: TextRole,
    pub quote: TextRole,
    pub body: TextRole,
    pub notes_h1: TextRole,
    pub notes_h2: TextRole,
    pub notes_h3: TextRole,
    pub card_split: TextRole,
    pub card_detail: TextRole,
    pub link_title: TextRole,
    pub link_url: TextRole,
    pub link_hero: TextRole,
    pub empty_title: TextRole,
    pub empty_text: TextRole,
    pub notice: TextRole,
}

/// The families and the roles.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Typography {
    /// The interface family.
    pub ui: String,
    /// The code family.
    pub mono: String,
    /// The roles.
    pub roles: Roles,
}

/// Corner radii, in points.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rounded {
    pub window: f32,
    pub row: f32,
    pub chip: f32,
    pub tile: f32,
    pub pill: f32,
    pub popover: f32,
    pub card: f32,
    pub hero: f32,
    pub favicon: f32,
}

/// Declares a struct of `f32` points, each field documented by its name.
macro_rules! points {
    ($(#[$meta:meta])* $name:ident { $($field:ident),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            $(pub $field: f32,)*
        }
    };
}

points!(
    /// The GPUI Kit Design Guides' spacing ramp: every spacing value is one of these.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "a test keeps every spacing token on it; views read the tokens")
    )]
    Scale {
        xxs,
        xs,
        sm,
        md,
        lg,
        xl,
        xxl
    }
);
points!(
    /// The header's spacing.
    HeaderSpacing { gap }
);
points!(
    /// The list's spacing.
    ListSpacing { pad, gap }
);
points!(
    /// A row's spacing.
    RowSpacing {
        pad_x,
        gap,
        text_gap,
        trailing_gap,
        tags_gap
    }
);
points!(
    /// The entry view's spacing.
    PaneSpacing {
        split_pad_y,
        detail_pad_y,
        gap,
        header_gap
    }
);
points!(
    /// The footer's spacing.
    FooterSpacing {
        gap,
        item_gap,
        left_gap
    }
);
points!(
    /// The action panel's spacing.
    PanelSpacing {
        pad,
        row_pad_x,
        row_gap,
        section_pad_top,
        section_pad_x,
        section_pad_bottom,
        rule_margin,
        search_pad_x,
        search_gap,
        crumb_pad_x,
        crumb_gap,
        swatch_gap
    }
);
points!(
    /// The filter pill's spacing.
    PillSpacing { pad_x, pad_y, gap }
);
points!(
    /// A chip's spacing.
    ChipSpacing {
        pad_x,
        link_pad_x,
        link_gap
    }
);
points!(
    /// A keycap's spacing: `gap` between the caps of one shortcut.
    KeycapSpacing { gap }
);
points!(
    /// The empty view's spacing.
    EmptySpacing {
        pad_x,
        icon_gap,
        title_gap,
        bar_gap,
        summary_pad_x,
        summary_pad_top,
        summary_pad_bottom
    }
);
points!(
    /// The quote's spacing.
    QuoteSpacing { pad_left, pad_y }
);
points!(
    /// The command card's spacing.
    CardSpacing {
        pad_x,
        pad_y,
        pad_right,
        copy_inset
    }
);
points!(
    /// The link hero's spacing.
    LinkHeroSpacing { pad_x, pad_y, gap }
);
points!(
    /// The Links section's spacing.
    LinksSpacing {
        gap,
        label_gap,
        label_pad_top,
        label_pad_bottom,
        row_pad_x,
        row_gap
    }
);
points!(
    /// The notice's spacing.
    NoticeSpacing { gap, hint_gap, bottom }
);

/// Spacing, by component.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spacing {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "read by the test that keeps every spacing token on it")
    )]
    pub scale: Scale,
    pub header: HeaderSpacing,
    pub list: ListSpacing,
    pub row: RowSpacing,
    pub pane: PaneSpacing,
    pub footer: FooterSpacing,
    pub panel: PanelSpacing,
    pub pill: PillSpacing,
    pub chip: ChipSpacing,
    pub keycap: KeycapSpacing,
    pub empty: EmptySpacing,
    pub quote: QuoteSpacing,
    pub card: CardSpacing,
    pub link_hero: LinkHeroSpacing,
    pub links: LinksSpacing,
    pub notice: NoticeSpacing,
}

points!(
    /// The window's sizes.
    WindowSize {
        width,
        height,
        expanded_share
    }
);
points!(
    /// The header's sizes; `pill_min_width` keeps the filter pill's width when its label changes.
    HeaderSize {
        height,
        icon,
        pill_icon,
        pill_max_width,
        pill_min_width
    }
);
points!(
    /// A row's sizes; `key_slot` holds `↵` or `⌘ n` at one width.
    RowSize {
        height,
        bar_width,
        bar_inset,
        glow,
        glow_alpha,
        max_tags,
        key_slot
    }
);
points!(
    /// A chip's sizes; `link_outline_alpha` is the link pill's outline.
    ChipSize {
        height,
        icon,
        link_icon,
        link_outline_alpha
    }
);
points!(
    /// A keycap's sizes: one key's cap, and a word key's (`esc`).
    KeycapSize {
        height,
        width,
        word_width
    }
);
points!(
    /// The type tile's sizes.
    TileSize {
        size,
        icon,
        small,
        small_icon,
        mini,
        mini_icon,
        alpha
    }
);
points!(
    /// The favicon's sizes.
    FaviconSize { size }
);
points!(
    /// The action panel's sizes.
    PanelSize {
        width,
        filter_width,
        row,
        search,
        crumb,
        max_height,
        chevron,
        search_icon,
        crumb_icon,
        check,
        swatch
    }
);
points!(
    /// The footer's sizes.
    FooterSize {
        height,
        dot,
        dot_glow,
        dot_glow_alpha
    }
);
/// The split's shares.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitSize {
    pub list: f32,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "read by shortcuts_view details pane in Task 13")
    )]
    pub details: f32,
}
/// The shortcuts list's sizes.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShortcutsSize {
    #[cfg_attr(not(test), expect(dead_code, reason = "read by shortcut_row in Task 11"))]
    pub row: f32,
    #[cfg_attr(not(test), expect(dead_code, reason = "read by app_heading in Task 11"))]
    pub heading: f32,
    #[cfg_attr(not(test), expect(dead_code, reason = "read by app_heading in Task 11"))]
    pub heading_gap_top: f32,
    #[cfg_attr(not(test), expect(dead_code, reason = "read by app_heading in Task 11"))]
    pub heading_gap_bottom: f32,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "read by shortcuts_view group label in Task 11")
    )]
    pub group: f32,
    #[cfg_attr(not(test), expect(dead_code, reason = "read by app_heading in Task 11"))]
    pub app_icon: f32,
    #[cfg_attr(not(test), expect(dead_code, reason = "read by status_icon in Task 11"))]
    pub status_icon: f32,
    #[cfg_attr(not(test), expect(dead_code, reason = "read by app_heading in Task 11"))]
    pub chevron: f32,
}
points!(
    /// The empty view's sizes.
    EmptySize {
        icon,
        text_max_width,
        bar_width,
        bar_height
    }
);
points!(
    /// The detail screen's scrolling.
    DetailSize { scroll_step }
);
points!(
    /// The hero's sizes.
    HeroSize {
        thumb_split,
        thumb_detail,
        link_icon
    }
);
points!(
    /// The quote's sizes.
    QuoteSize { bar }
);
points!(
    /// The Links section's sizes.
    LinksSize {
        row,
        url_chars,
        title_share
    }
);
points!(
    /// The notice's sizes.
    NoticeSize {
        width,
        icon,
        check,
        ring_fill,
        ring_border
    }
);
points!(
    /// Borders.
    BorderSize { hairline }
);
points!(
    /// The pane's sizes.
    PaneSize { fact_label, tint_alpha }
);

/// Component sizes.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Components {
    pub window: WindowSize,
    pub header: HeaderSize,
    pub row: RowSize,
    pub chip: ChipSize,
    pub keycap: KeycapSize,
    pub tile: TileSize,
    pub favicon: FaviconSize,
    pub panel: PanelSize,
    pub footer: FooterSize,
    pub split: SplitSize,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "read by shortcut components and view in Tasks 10-11")
    )]
    pub shortcuts: ShortcutsSize,
    pub empty: EmptySize,
    pub hero: HeroSize,
    pub quote: QuoteSize,
    pub links: LinksSize,
    pub notice: NoticeSize,
    pub border: BorderSize,
    pub detail: DetailSize,
    pub pane: PaneSize,
}

/// Every design token.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Design {
    /// The theme kbx uses when config.toml names none.
    pub theme: String,
    /// The active theme's colours (`crate::theme` sets them); kbx's until it does.
    #[serde(skip, default = "native_colors")]
    pub colors: Colors,
    /// Families and type roles.
    pub typography: Typography,
    /// Corner radii.
    pub rounded: Rounded,
    /// Spacing.
    pub spacing: Spacing,
    /// Component sizes.
    pub components: Components,
}

impl Design {
    /// The window's content edge: the list's padding plus a row's, so the header,
    /// footer, panes and notice line up with the rows' content.
    #[must_use]
    pub fn content_inset(&self) -> f32 {
        self.spacing.list.pad + self.spacing.row.pad_x
    }
}

/// Parses the YAML front matter of `markdown`.
///
/// # Errors
///
/// No front matter, YAML that does not parse, or tokens of the wrong shape.
pub fn parse(markdown: &str) -> Result<Design, DesignError> {
    let rest = markdown.strip_prefix("---\n").ok_or(DesignError::NoFrontMatter)?;
    let end = rest.find("\n---\n").ok_or(DesignError::NoFrontMatter)?;
    let node = kbx_domain::yaml::load(&rest[..end])
        .map_err(|error| DesignError::Yaml(error.to_string()))?
        .ok_or(DesignError::NoFrontMatter)?;
    serde_json::from_value(kbx_domain::yaml::to_json(&node)).map_err(|error| DesignError::Shape(error.to_string()))
}

/// `JetBrains` Mono's ligatures and contextual alternates off: code reads as it is copied.
#[must_use]
pub fn no_ligatures() -> FontFeatures {
    FontFeatures(Arc::new(vec![("liga".into(), 0), ("calt".into(), 0)]))
}

/// Tabular digits: a count keeps its width as its digits change (Inter's `tnum`).
#[must_use]
pub fn tabular_digits() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}

/// The bundled fonts: Inter 400, 500, 600 and 400 italic, then `JetBrains` Mono 400 and 500.
pub const FONTS: [&[u8]; 6] = [
    include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../../assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/Inter-Italic.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMono-Medium.ttf"),
];

/// Registers the bundled fonts with GPUI's text system.
///
/// # Errors
///
/// The platform rejected a font.
pub fn load_fonts(cx: &gpui_kit::App) -> gpui_kit::Result<()> {
    cx.text_system()
        .add_fonts(FONTS.iter().map(|font| std::borrow::Cow::Borrowed(*font)).collect())
}

/// Applies a type role: family, size, weight, line height, italic; ligatures off for mono.
pub trait TextRoleExt: Styled + Sized {
    /// Draws text in `role`.
    #[must_use]
    fn text_role(self, role: &TextRole) -> Self {
        let typography = &design().typography;
        let family = match role.family {
            Family::Ui => typography.ui.clone(),
            Family::Mono => typography.mono.clone(),
        };
        let mut this = self
            .font_family(family)
            .text_size(pt(role.size))
            .font_weight(FontWeight(role.weight));
        if let Some(line_height) = role.line_height {
            this = this.line_height(pt(line_height));
        }
        if role.italic {
            this = this.italic();
        }
        if role.family == Family::Mono {
            this = this.font_features(no_ligatures());
        }
        this
    }
}

impl<T: Styled> TextRoleExt for T {}

/// Close-out D3: the pane has the keys — a 1 pt mauve bar on its left edge, no glow (21-pane-focus, A).
#[must_use]
pub fn focus_bar<T: Styled + FluentBuilder>(el: T, focused: bool) -> T {
    let d = design();
    el.when(focused, |el| {
        el.border_l(pt(d.components.border.hairline))
            .border_color(d.colors.mauve)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{rgb, rgba};

    #[test]
    fn reads_the_tokens_of_design_md() {
        let d = parse(DESIGN_MD).unwrap();
        assert_eq!(d.colors.window, Hsla::from(rgb(0x0024_273A)));
        assert_eq!(d.colors.edge, Hsla::from(rgba(0x6E73_8D1A)));
        assert_eq!(d.theme, "kbx");
        assert_eq!(d.typography.ui, "Inter");
        assert_eq!(d.typography.mono, "JetBrains Mono");
        assert!((d.typography.roles.title.size - 13.).abs() < f32::EPSILON);
        assert!((d.components.row.height - 56.).abs() < f32::EPSILON);
        assert!((d.components.split.list - 0.34).abs() < f32::EPSILON);
        assert!((d.rounded.window - 14.).abs() < f32::EPSILON);
    }

    #[test]
    fn reads_the_shortcut_sizes() {
        let d = parse(DESIGN_MD).unwrap();
        let near = |a: f32, b: f32| (a - b).abs() < f32::EPSILON;
        assert!(near(d.components.shortcuts.row, 36.));
        assert!(near(d.components.shortcuts.heading, 32.));
        assert!(near(d.components.shortcuts.heading_gap_top, 8.));
        assert!(near(d.components.shortcuts.heading_gap_bottom, 4.));
        assert!(near(d.components.shortcuts.group, 24.));
        assert!(near(d.components.shortcuts.app_icon, 20.));
        assert!(near(d.components.shortcuts.status_icon, 12.));
        assert!(near(d.components.shortcuts.chevron, 14.));
        assert!(near(d.components.split.details, 0.36));
    }

    #[test]
    fn reads_the_keycap_and_slot_tokens() {
        let d = parse(DESIGN_MD).unwrap();
        let near = |a: f32, b: f32| (a - b).abs() < f32::EPSILON;
        let k = &d.components.keycap;
        assert!(near(k.height, 20.) && near(k.width, 20.) && near(k.word_width, 28.));
        assert!(near(d.spacing.keycap.gap, 2.));
        let role = &d.typography.roles.keycap;
        assert_eq!(role.family, Family::Ui);
        assert!(near(role.size, 10.) && near(role.weight, 400.));
        assert!(near(d.components.row.key_slot, 42.));
        assert!(near(d.components.header.pill_min_width, 160.));
        assert!(near(d.components.chip.link_outline_alpha, 0.45));
    }

    #[test]
    fn keeps_every_spacing_on_the_ramp() {
        let d = parse(DESIGN_MD).unwrap();
        let s = &d.spacing.scale;
        let ramp = [0., s.xxs, s.xs, s.sm, s.md, s.lg, s.xl, s.xxl];
        assert_eq!(ramp, [0., 2., 4., 8., 12., 16., 24., 32.]);
        // Composite clearances, not gaps.
        let exceptions = ["card.pad_right", "notice.bottom"];
        let rest = DESIGN_MD.strip_prefix("---\n").unwrap();
        let front = &rest[..rest.find("\n---\n").unwrap()];
        let json = kbx_domain::yaml::to_json(&kbx_domain::yaml::load(front).unwrap().unwrap());
        for (component, fields) in json["spacing"].as_object().unwrap() {
            if component == "scale" {
                continue;
            }
            for (field, value) in fields.as_object().unwrap() {
                let name = format!("{component}.{field}");
                #[expect(clippy::cast_possible_truncation, reason = "token values are small whole points")]
                let v = value.as_f64().unwrap() as f32;
                assert!(
                    exceptions.contains(&name.as_str()) || ramp.iter().any(|r| (r - v).abs() < f32::EPSILON),
                    "spacing.{name} = {v} is off the ramp"
                );
            }
        }
    }

    #[test]
    fn shares_one_content_edge() {
        let d = parse(DESIGN_MD).unwrap();
        assert!((d.content_inset() - (d.spacing.list.pad + d.spacing.row.pad_x)).abs() < f32::EPSILON);
        assert!((d.content_inset() - 20.).abs() < f32::EPSILON);
    }

    #[test]
    fn rejects_a_file_without_front_matter_or_with_a_missing_token() {
        assert!(matches!(parse("# Design\n"), Err(DesignError::NoFrontMatter)));
        let without_theme = DESIGN_MD.replacen("theme: kbx\n", "", 1);
        assert!(matches!(parse(&without_theme), Err(DesignError::Shape(_))));
    }

    #[test]
    fn converts_points_to_rems_at_sixteen_points_per_rem() {
        assert_eq!(pt(16.), rems(1.));
        assert_eq!(pt(8.), rems(0.5));
    }

    #[test]
    fn names_the_seven_hues_after_catppuccin() {
        let c = &design().colors;
        assert_eq!(c.hue(Hue::Purple), c.mauve);
        assert_eq!(c.hue(Hue::Magenta), c.pink);
        assert_eq!(c.hue(Hue::Orange), c.peach);
        assert_eq!(c.named("green"), Some(c.green));
        assert_eq!(c.named("teal"), None);
    }

    #[test]
    fn gives_gpui_kit_the_tokens() {
        let theme: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/fixtures/kbx-gpui-theme.json")).unwrap();
        let colors = &theme["themes"][0]["colors"];
        let token = |key: &str| hex(colors[key].as_str().unwrap()).unwrap();
        let c = &design().colors;
        assert_eq!(token("popover.background"), c.mantle);
        assert_eq!(token("foreground"), c.text);
        assert_eq!(token("muted.foreground"), c.muted);
        assert_eq!(token("border"), c.selected);
        assert_eq!(token("caret"), c.mauve);
        assert_eq!(token("background").a, 0., "the window draws its own rounded surface");
    }

    /// Whether `font` names `family` in its name table (UTF-16 big-endian, as TrueType stores it).
    fn names_family(font: &[u8], family: &str) -> bool {
        let needle: Vec<u8> = family.encode_utf16().flat_map(u16::to_be_bytes).collect();
        font.windows(needle.len()).any(|window| window == needle.as_slice())
    }

    #[test]
    fn bundles_the_families_the_tokens_name() {
        let typography = &design().typography;
        for font in FONTS {
            assert_eq!(&font[..4], &[0, 1, 0, 0], "a TrueType font");
        }
        for font in &FONTS[..4] {
            assert!(names_family(font, &typography.ui));
        }
        for font in &FONTS[4..] {
            assert!(names_family(font, &typography.mono));
        }
    }
}
