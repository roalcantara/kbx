//! Shortcut details pane: clashes by status, harmless key sharing, provenance, and how to change.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, Div, Hsla, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, relative, svg,
};
use kbx_domain::board::{Board, Status, Use, Verdict};
use kbx_domain::contexts::Layer;
use kbx_domain::find::Query;
use kbx_domain::plan::Move;

use crate::catalog::{Messages, fill};
use crate::ui::design::{TextRoleExt as _, design, pt};
use crate::ui::shortcut_row::{cap_runs, caps};
use crate::ui::status_icon;

/// Maximum uses displayed in any single details section before `"and N more"`.
const MAX_USES: usize = 6;

/// One heading + lines block in the shortcut details pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// Status icon for clash/planned headings (the same icon the rows draw), or `None` for info sections.
    pub icon: Option<Status>,
    /// Heading label (from the catalog).
    pub title: String,
    /// Body lines under the heading.
    pub lines: Vec<String>,
}

/// Builds the ordered detail sections for `board.entries()[entry]`.
#[must_use]
pub fn sections(board: &Board, entry: usize, messages: &Messages) -> Vec<Section> {
    let Some(judged) = board.entries().get(entry) else {
        return Vec::new();
    };
    let shortcut = &judged.shortcut;
    let contexts = board.contexts();
    let mut out = Vec::new();

    if let Some(planned) = &judged.planned {
        out.push(Section {
            icon: Some(Status::Planned),
            title: status_icon::label(Status::Planned, messages).to_string(),
            lines: vec![fill(
                &messages.details_planned_line,
                &[("from", &shortcut.keys.pretty()), ("to", &planned.pretty())],
            )],
        });
    }

    out.extend(use_sections(board, entry, &judged.uses, messages));

    let works_line = if shortcut.system_wide || contexts.is_everywhere(&shortcut.app) {
        messages.details_everywhere.clone()
    } else {
        fill(&messages.details_in_app, &[("app", &shortcut.app)])
    };
    out.push(Section {
        icon: None,
        title: messages.details_works.clone(),
        lines: vec![works_line],
    });

    // The menu a shortcut is in is a detail of its row; Defined In says it here.
    let is_menu = |detail: &str| {
        shortcut
            .defined_in
            .as_deref()
            .is_some_and(|place| place.contains(detail))
    };
    if let Some(detail) = shortcut.detail.as_deref().filter(|d| !d.is_empty() && !is_menu(d)) {
        out.push(Section {
            icon: None,
            title: messages.details_what_it_does.clone(),
            lines: vec![detail.to_string()],
        });
    }

    let source_label = shortcut.source.label();
    let defined = match shortcut.defined_in.as_deref().filter(|d| !d.is_empty()) {
        Some(path) => format!("{source_label}  {path}"),
        None => source_label.to_string(),
    };
    out.push(Section {
        icon: None,
        title: messages.details_defined_in.clone(),
        lines: vec![defined],
    });

    if let Some(id) = shortcut.id.as_deref().filter(|s| !s.is_empty()) {
        out.push(Section {
            icon: None,
            title: messages.details_command_id.clone(),
            lines: vec![id.to_string()],
        });
    }

    if shortcut.unread_default {
        out.push(Section {
            icon: None,
            title: messages.details_note.clone(),
            lines: vec![messages.details_macos_default.clone()],
        });
    }

    let change = shortcut
        .change
        .as_deref()
        .filter(|s| !s.is_empty())
        .or_else(|| contexts.change.get(&shortcut.app).map(String::as_str));
    if let Some(how) = change {
        out.push(Section {
            icon: None,
            title: messages.details_how_to_change.clone(),
            lines: vec![how.to_string()],
        });
    }

    out
}

/// What else uses the keys: the clash sections, then the uses that do no harm.
#[must_use]
pub(super) fn use_sections(board: &Board, entry: usize, uses: &[Use], messages: &Messages) -> Vec<Section> {
    let mut out = clash_sections(board, entry, uses, messages);

    let mut harmless: Vec<&Use> = uses
        .iter()
        .filter(|u| !matches!(u.verdict, Verdict::Clash(_)))
        .collect();
    if !harmless.is_empty() {
        // Active-together uses (SameResult, Variant) come before NeverTogether.
        harmless.sort_by_key(|u| u.verdict == Verdict::NeverTogether);
        let lines = format_use_lines(board, entry, &harmless, messages);
        out.push(Section {
            icon: None,
            title: messages.details_also_uses.clone(),
            lines,
        });
    }
    out
}

/// Builds the clash sections (`ClashesHere`, `ClashesElsewhere`, `MayClash`) for `uses`.
#[must_use]
fn clash_sections(board: &Board, entry: usize, uses: &[Use], messages: &Messages) -> Vec<Section> {
    let mut out = Vec::new();
    for status in [Status::ClashesHere, Status::ClashesElsewhere, Status::MayClash] {
        let matching: Vec<&Use> = uses.iter().filter(|u| u.verdict == Verdict::Clash(status)).collect();
        if matching.is_empty() {
            continue;
        }
        out.push(Section {
            icon: Some(status),
            title: status_icon::label(status, messages).to_string(),
            lines: format_use_lines(board, entry, &matching, messages),
        });
    }
    out
}

fn format_use_lines(board: &Board, entry: usize, uses: &[&Use], messages: &Messages) -> Vec<String> {
    let mut lines: Vec<String> = uses
        .iter()
        .take(MAX_USES)
        .map(|u| use_line(board, entry, u, messages))
        .collect();
    if uses.len() > MAX_USES {
        lines.push(fill(
            &messages.details_and_more,
            &[("count", &(uses.len() - MAX_USES).to_string())],
        ));
    }
    lines
}

fn use_line(board: &Board, entry: usize, u: &Use, messages: &Messages) -> String {
    let me = &board.entries()[entry].shortcut;
    let other = &board.entries()[u.other].shortcut;
    let phrase = use_phrase(board, me, other, u, messages);
    format!("{}  {} · {phrase}", other.app, other.name)
}

fn use_phrase(
    board: &Board,
    me: &kbx_domain::shortcut::Shortcut,
    other: &kbx_domain::shortcut::Shortcut,
    u: &Use,
    messages: &Messages,
) -> String {
    match u.verdict {
        Verdict::SameResult => messages.use_same_result.clone(),
        Verdict::NeverTogether => messages.use_never_together.clone(),
        Verdict::Variant => messages.use_same_app.clone(),
        Verdict::Clash(status) => {
            if other.app == me.app && status == Status::MayClash {
                return messages.use_depends_focus.clone();
            }
            let contexts = board.contexts();
            let base = if u.other_first {
                if contexts.is_unclear(&other.app) && contexts.is_inside(&me.app) {
                    &messages.use_may_get_first
                } else {
                    &messages.use_gets_first
                }
            } else {
                &messages.use_is_blocked
            };
            if status == Status::ClashesElsewhere {
                let host = elsewhere_host(board, me, other);
                fill(&messages.use_in_app, &[("phrase", base), ("app", host)])
            } else {
                base.clone()
            }
        }
    }
}

fn elsewhere_host<'a>(
    board: &'a Board,
    me: &'a kbx_domain::shortcut::Shortcut,
    other: &'a kbx_domain::shortcut::Shortcut,
) -> &'a str {
    let contexts = board.contexts();
    let my_layer = contexts.layer(me);
    let other_layer = contexts.layer(other);
    if contexts.is_host(&other.app) {
        &other.app
    } else if contexts.is_host(&me.app) || my_layer == Layer::App {
        &me.app
    } else if other_layer == Layer::App {
        &other.app
    } else {
        contexts.hosts.first().map_or(other.app.as_str(), String::as_str)
    }
}

/// Renders the right-hand details pane for `entry` at width `split.details`.
#[must_use]
pub(super) fn render_pane(board: &Board, entry: usize, messages: &Messages) -> AnyElement {
    let Some(judged) = board.entries().get(entry) else {
        return div().into_any_element();
    };
    let secs = sections(board, entry, messages);
    let runs = cap_runs(judged.keys(), &Query::default());
    pane_shell(judged.shortcut.name.clone(), caps(&runs, false), secs, None, messages).into_any_element()
}

/// Renders the details pane for a missing planned move (`NotFound`).
#[must_use]
pub(super) fn render_missing_pane(planned: &Move, messages: &Messages) -> AnyElement {
    let secs = vec![Section {
        icon: Some(Status::Planned),
        title: status_icon::label(Status::Planned, messages).to_string(),
        lines: vec![fill(
            &messages.details_planned_line,
            &[("from", &planned.from.pretty()), ("to", &planned.to.pretty())],
        )],
    }];
    let runs = cap_runs(&planned.to, &Query::default());
    pane_shell(planned.name.clone(), caps(&runs, false), secs, None, messages).into_any_element()
}

/// A right-hand pane: its title, keys and sections, then `extra`.
pub(super) fn pane_shell(
    title: String,
    keys_el: Div,
    secs: Vec<Section>,
    extra: Option<AnyElement>,
    messages: &Messages,
) -> Div {
    let d = design();
    let colors = &d.colors;
    v_flex()
        .w(relative(d.components.split.details))
        .flex_none()
        .h_full()
        .border_l(pt(d.components.border.hairline))
        .border_color(colors.edge)
        .child(
            v_flex()
                .id("details-scroll")
                .size_full()
                .overflow_y_scroll()
                .px(pt(d.content_inset()))
                .py(pt(d.spacing.pane.split_pad_y))
                .gap(pt(d.spacing.pane.gap))
                .child(
                    v_flex()
                        .gap(pt(d.spacing.pane.header_gap))
                        .child(
                            div()
                                .text_role(&d.typography.roles.heading)
                                .text_color(colors.text)
                                .child(title),
                        )
                        .child(keys_el),
                )
                .children(secs.into_iter().map(|sec| render_section(sec, messages)))
                .children(extra),
        )
}

/// A section's heading: its icon and its title in capitals.
pub(super) fn section_title(icon: &str, color: Hsla, title: &str) -> Div {
    let d = design();
    h_flex()
        .items_center()
        .gap(pt(d.spacing.chip.link_gap))
        .child(
            svg()
                .path(format!("icons/{icon}.svg"))
                .size(pt(d.components.shortcuts.status_icon))
                .text_color(color),
        )
        .child(
            div()
                .text_role(&d.typography.roles.section)
                .text_color(d.colors.faint)
                .child(title.to_uppercase()),
        )
}

fn render_section(sec: Section, messages: &Messages) -> Div {
    let d = design();
    let colors = &d.colors;
    let (icon_name, icon_color) = match sec.icon {
        Some(status) => (status_icon::icon_name(status), status_icon::color(status)),
        None if sec.title == messages.details_also_uses || sec.title == messages.move_free => ("check", colors.green),
        None if sec.title == messages.details_works => ("globe", colors.faint),
        None if sec.title == messages.details_defined_in => ("file-text", colors.faint),
        None if sec.title == messages.details_how_to_change => ("sliders-horizontal", colors.faint),
        None => ("info", colors.faint),
    };

    v_flex()
        .gap(pt(d.spacing.list.gap))
        .child(section_title(icon_name, icon_color, &sec.title))
        .children(sec.lines.into_iter().map(|line| {
            div()
                .text_role(&d.typography.roles.body)
                .text_color(colors.muted)
                .child(line)
        }))
}

#[cfg(test)]
mod tests {
    use kbx_domain::board::{Board, Status};
    use kbx_domain::keys::Keys;
    use kbx_domain::plan::Plan;
    use kbx_domain::shortcut::{Shortcut, Source};

    use super::*;
    use crate::assets::has_icon;
    use crate::catalog::Catalog;

    fn shortcut(app: &str, name: &str, keys: &str) -> Shortcut {
        Shortcut {
            app: app.to_string(),
            name: name.to_string(),
            keys: Keys::parse(keys).unwrap(),
            source: Source::Keyclash,
            bundle: None,
            group: None,
            detail: None,
            defined_in: Some(format!("{app} › Menu")),
            change: None,
            id: None,
            system_wide: false,
            unread_default: false,
            file: None,
        }
    }

    #[test]
    fn a_menu_is_not_what_a_shortcut_does() {
        let catalog = Catalog::default();
        let mut target = shortcut("Ghostty", "Toggle Full Screen", "fn+f");
        target.detail = Some("Window".to_string());
        target.defined_in = Some("Ghostty › Window › Toggle Full Screen".to_string());
        let board = Board::new(vec![target], catalog.contexts.clone(), &Plan::default(), None);
        let secs = sections(&board, 0, &catalog.messages);
        assert!(secs.iter().all(|s| s.title != "What It Does"));
    }

    #[test]
    fn details_explain_each_use() {
        let catalog = Catalog::default();
        let mut target = shortcut("Ghostty", "Toggle Full Screen", "fn+f");
        target.detail = Some("Fills the window".to_string());
        target.change = Some("~/.config/ghostty/config".to_string());

        let mut fn_clash = shortcut("fn layer", "Fullscreen inside space", "fn+f");
        fn_clash.system_wide = true;
        let same_app = shortcut("Ghostty", "Alt Full Screen", "fn+f");
        let same_name = shortcut("Finder", "Toggle Full Screen", "fn+f");

        let mut list = vec![target, fn_clash, same_app, same_name];
        for n in 1..=7 {
            list.push(shortcut(&format!("OtherApp{n}"), &format!("Action {n}"), "fn+f"));
        }

        let board = Board::new(list, catalog.contexts.clone(), &Plan::default(), Some("Ghostty"));
        let secs = sections(&board, 0, &catalog.messages);

        assert_eq!(secs[0].icon, Some(Status::ClashesHere));
        assert_eq!(secs[0].title, "Clashes Here");
        assert!(secs[0].lines[0].contains("fn layer") && secs[0].lines[0].contains("gets the keys first"));

        assert_eq!(secs[1].icon, Some(Status::MayClash));
        assert_eq!(secs[1].title, "May Clash");
        assert!(secs[1].lines[0].contains("depends on what is focused"));

        let also = secs.iter().find(|s| s.title == "Also Uses These Keys").unwrap();
        assert_eq!(also.icon, None);
        assert!(
            also.lines[0].contains("same result"),
            "active-together uses come first: {:?}",
            also.lines
        );
        assert_eq!(also.lines.len(), 7, "6 uses + 'and N more': {:?}", also.lines);
        assert_eq!(also.lines[6], "and 2 more");

        let works = secs.iter().find(|s| s.title == "Works").unwrap();
        assert_eq!(works.lines, ["In Ghostty"]);

        let what = secs.iter().find(|s| s.title == "What It Does").unwrap();
        assert_eq!(what.lines, ["Fills the window"]);

        let defined = secs.iter().find(|s| s.title == "Defined In").unwrap();
        assert!(defined.lines[0].contains("Ghostty › Menu"));

        let how = secs.iter().find(|s| s.title == "How to Change").unwrap();
        assert_eq!(how.lines, ["~/.config/ghostty/config"]);

        // Seventh use in a single clash status becomes "and 1 more".
        let mut seven_same = vec![shortcut("Ghostty", "Base", "ctrl+k")];
        for n in 1..=7 {
            seven_same.push(shortcut("Ghostty", &format!("Dup {n}"), "ctrl+k"));
        }
        let board7 = Board::new(seven_same, catalog.contexts.clone(), &Plan::default(), Some("Ghostty"));
        let secs7 = sections(&board7, 0, &catalog.messages);
        let may = secs7.iter().find(|s| s.icon == Some(Status::MayClash)).unwrap();
        assert_eq!(may.lines.len(), 7);
        assert_eq!(may.lines[6], "and 1 more");

        for icon in ["check", "globe", "file-text", "sliders-horizontal", "info"] {
            assert!(has_icon(icon), "details icon {icon} must be bundled");
        }
    }

    #[test]
    fn says_when_a_macos_default_was_not_read() {
        let catalog = Catalog::default();
        let mut mac_default = shortcut("macOS", "Minimize", "cmd+m");
        mac_default.system_wide = true;
        mac_default.unread_default = true;
        let plain = shortcut("Ghostty", "New Window", "cmd+n");

        let board = Board::new(
            vec![mac_default, plain],
            catalog.contexts.clone(),
            &Plan::default(),
            Some("Ghostty"),
        );

        let with_note = sections(&board, 0, &catalog.messages);
        let note = with_note.iter().find(|s| s.title == "Note").unwrap();
        assert_eq!(note.lines, ["A macOS default, not read from your settings"]);

        let without_note = sections(&board, 1, &catalog.messages);
        assert!(without_note.iter().all(|s| s.title != "Note"));
    }

    #[test]
    fn shows_the_internal_id() {
        let catalog = Catalog::default();
        let mut vscode = shortcut("VS Code", "Toggle Panel", "cmd+j");
        vscode.id = Some("workbench.action.togglePanel".to_string());
        let plain = shortcut("Ghostty", "New Window", "cmd+n");

        let board = Board::new(
            vec![vscode, plain],
            catalog.contexts.clone(),
            &Plan::default(),
            Some("VS Code"),
        );

        let with_id = sections(&board, 0, &catalog.messages);
        let cmd_id = with_id.iter().find(|s| s.title == "Command ID").unwrap();
        assert_eq!(cmd_id.lines, ["workbench.action.togglePanel"]);

        let without_id = sections(&board, 1, &catalog.messages);
        assert!(without_id.iter().all(|s| s.title != "Command ID"));
    }
}
