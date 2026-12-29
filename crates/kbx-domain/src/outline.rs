//! Flat, virtual-list-ready outline of shortcuts: app order, headings, groups, free keys, and selection stepping.

use std::collections::{BTreeMap, BTreeSet};

use indexmap::IndexMap;

use crate::board::{Board, Status};
use crate::contexts::Contexts;
use crate::find::Query;
use crate::keys::Keys;
use crate::plan::Move;

/// Maximum number of free key combinations placed on a single [`Line::Free`] row.
pub const FREE_PER_LINE: usize = 16;

/// Active filter selected in the filter popover.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Filter {
    /// Show every app and status.
    #[default]
    All,
    /// Show only shortcuts with one clash/planned status.
    Status(Status),
    /// Show only shortcuts belonging to one app.
    App(String),
}

/// How an app relates to the user's current foreground context.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Presence {
    /// The app currently in front.
    InFront,
    /// Always active (Everywhere) or active inside the front host (Inside).
    ActiveNow,
    /// Running in the background.
    Running,
    /// Not currently running.
    NotRunning,
}

/// Header line for one app section in the shortcuts list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppLine {
    /// Canonical app name.
    pub app: String,
    /// Current presence relative to the front app.
    pub presence: Presence,
    /// Per-status counts matching [`Status::ALL`] order over this app's visible shortcuts.
    pub totals: [usize; 4],
    /// Number of matching shortcuts in this app.
    pub count: usize,
    /// Whether this app's rows are currently collapsed into this heading.
    pub collapsed: bool,
}

/// One flat line in the virtualized shortcuts list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// Heading for the Free Keys section when searching only modifiers.
    FreeHeading {
        /// The app the free keys were computed for.
        app: String,
    },
    /// Up to [`FREE_PER_LINE`] free key combinations on one line.
    Free(Vec<Keys>),
    /// Sticky app section heading (selectable when collapsed).
    App(AppLine),
    /// Subgroup label within an app.
    Group(String),
    /// One shortcut row, indexing into [`Board::entries`].
    Shortcut(usize),
    /// A planned move whose original shortcut is no longer present (shown only in the Planned filter).
    NotFound(Move),
}

/// The laid-out list of lines and total matching shortcut count.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outline {
    /// Flat lines in display order.
    pub lines: Vec<Line>,
    /// Total number of matching shortcuts (as if every app were expanded), plus missing moves in Planned.
    pub results: usize,
}

impl Outline {
    /// Builds the flat outline for `board` under `query`, `filter`, `collapsed`, `running`, and `missing`.
    #[must_use]
    pub fn new(
        board: &Board,
        query: &Query,
        filter: &Filter,
        collapsed: &BTreeSet<String>,
        running: &[String],
        missing: &[Move],
    ) -> Self {
        let mut lines = Vec::new();
        let mut results = 0;

        // Free keys section comes first when searching only modifiers (and not filtering by a status).
        if let Some(mods) = query.only_modifiers()
            && !matches!(filter, Filter::Status(_))
        {
            let target = match filter {
                Filter::App(app) => Some(app.as_str()),
                Filter::All => board
                    .front()
                    .or_else(|| board.contexts().everywhere.first().map(String::as_str)),
                Filter::Status(_) => None,
            };
            if let Some(app) = target {
                let free = board.free(app, mods);
                lines.push(Line::FreeHeading { app: app.to_string() });
                if free.is_empty() {
                    lines.push(Line::Free(Vec::new()));
                } else {
                    for chunk in free.chunks(FREE_PER_LINE) {
                        lines.push(Line::Free(chunk.to_vec()));
                    }
                }
            }
        }

        // Collect matching entry indices per app.
        let mut by_app: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (idx, entry) in board.entries().iter().enumerate() {
            if !query.matches(entry) {
                continue;
            }
            let keep = match filter {
                Filter::All => true,
                Filter::Status(status) => entry.has(*status),
                Filter::App(app) => entry.shortcut.app == *app,
            };
            if keep {
                by_app.entry(entry.shortcut.app.clone()).or_default().push(idx);
            }
        }

        let mut apps: Vec<(String, Vec<usize>)> = by_app.into_iter().collect();
        sort_apps(&mut apps, board, running, |(name, _)| name.as_str());

        for (app, indices) in apps {
            let count = indices.len();
            results += count;
            let mut totals = [0usize; 4];
            for &idx in &indices {
                let entry = &board.entries()[idx];
                for (slot, status) in Status::ALL.iter().enumerate() {
                    if entry.has(*status) {
                        totals[slot] += 1;
                    }
                }
            }
            let presence = app_presence(board.contexts(), board.front(), running, &app);
            let is_collapsed = collapsed.contains(&app);
            lines.push(Line::App(AppLine {
                app,
                presence,
                totals,
                count,
                collapsed: is_collapsed,
            }));

            if is_collapsed {
                continue;
            }

            let mut ungrouped = Vec::new();
            let mut grouped: IndexMap<&str, Vec<usize>> = IndexMap::new();
            for idx in indices {
                match board.entries()[idx].shortcut.group.as_deref() {
                    Some(g) => grouped.entry(g).or_default().push(idx),
                    None => ungrouped.push(idx),
                }
            }

            let show_group_labels = !(ungrouped.is_empty() && grouped.len() == 1);
            for idx in ungrouped {
                lines.push(Line::Shortcut(idx));
            }
            for (group_name, group_indices) in grouped {
                if show_group_labels {
                    lines.push(Line::Group(group_name.to_string()));
                }
                for idx in group_indices {
                    lines.push(Line::Shortcut(idx));
                }
            }
        }

        if matches!(filter, Filter::Status(Status::Planned)) {
            for planned in missing {
                lines.push(Line::NotFound(planned.clone()));
                results += 1;
            }
        }

        Self { lines, results }
    }

    /// Whether `line` can hold the selection cursor: shortcuts, collapsed headings, and moves not found.
    #[must_use]
    pub fn selectable(&self, line: usize) -> bool {
        match self.lines.get(line) {
            Some(Line::Shortcut(_) | Line::NotFound(_)) => true,
            Some(Line::App(app)) => app.collapsed,
            _ => false,
        }
    }

    /// Steps `by` selectable lines from `from`, clamped to the first/last selectable line.
    #[must_use]
    pub fn step(&self, from: Option<usize>, by: isize) -> Option<usize> {
        let selectables: Vec<usize> = (0..self.lines.len()).filter(|&i| self.selectable(i)).collect();
        if selectables.is_empty() {
            return None;
        }
        let Some(current) = from else {
            return if by >= 0 {
                selectables.first().copied()
            } else {
                selectables.last().copied()
            };
        };
        let pos = match selectables.binary_search(&current) {
            Ok(p) => p,
            Err(insert) => insert.min(selectables.len() - 1),
        };
        let target = pos.saturating_add_signed(by).min(selectables.len() - 1);
        selectables.get(target).copied()
    }

    /// Returns the index of the sticky heading covering `line`, if any.
    #[must_use]
    pub fn heading_of(&self, line: usize) -> Option<usize> {
        if self.lines.is_empty() {
            return None;
        }
        let start = line.min(self.lines.len() - 1);
        (0..=start)
            .rev()
            .find(|&i| matches!(self.lines[i], Line::App(_) | Line::FreeHeading { .. }))
    }
}

/// Computes an app's [`Presence`] given contexts, front app, and running apps.
#[must_use]
pub fn app_presence(contexts: &Contexts, front: Option<&str>, running: &[String], app: &str) -> Presence {
    if front == Some(app) {
        return Presence::InFront;
    }
    let front_is_host = front.is_some_and(|f| contexts.is_host(f));
    if (contexts.is_inside(app) && front_is_host) || contexts.is_everywhere(app) {
        return Presence::ActiveNow;
    }
    if running.iter().any(|r| r.eq_ignore_ascii_case(app)) {
        return Presence::Running;
    }
    Presence::NotRunning
}

/// Returns all apps present on `board` in the list's display order, with their presence and total counts.
#[must_use]
pub fn ordered_apps(board: &Board, running: &[String]) -> Vec<(String, Presence, usize)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for entry in board.entries() {
        *counts.entry(entry.shortcut.app.clone()).or_default() += 1;
    }
    let mut apps: Vec<(String, Presence, usize)> = counts
        .into_iter()
        .map(|(app, count)| {
            let presence = app_presence(board.contexts(), board.front(), running, &app);
            (app, presence, count)
        })
        .collect();
    sort_apps(&mut apps, board, running, |(name, _, _)| name.as_str());
    apps
}

fn sort_apps<T>(items: &mut [T], board: &Board, running: &[String], app_of: impl Fn(&T) -> &str) {
    items.sort_by(|a, b| {
        app_sort_key(board.contexts(), board.front(), running, app_of(a)).cmp(&app_sort_key(
            board.contexts(),
            board.front(),
            running,
            app_of(b),
        ))
    });
}

fn app_sort_key(contexts: &Contexts, front: Option<&str>, running: &[String], app: &str) -> (u8, usize, String) {
    if front == Some(app) {
        return (0, 0, String::new());
    }
    let front_is_host = front.is_some_and(|f| contexts.is_host(f));
    if front_is_host && let Some(pos) = contexts.inside.iter().position(|a| a == app) {
        return (1, pos, String::new());
    }
    if let Some(pos) = contexts.everywhere.iter().position(|a| a == app) {
        return (2, pos, String::new());
    }
    if running.iter().any(|r| r.eq_ignore_ascii_case(app)) {
        return (3, 0, app.to_lowercase());
    }
    (4, 0, app.to_lowercase())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::board::{Board, Status};
    use crate::contexts::tests::sample_contexts;
    use crate::find::Query;
    use crate::keys::Keys;
    use crate::merge::tests::fixture_merged;
    use crate::plan::{Move, Plan};
    use crate::shortcut::test_shortcut as make;

    fn app_order(outline: &Outline) -> Vec<(&str, Presence)> {
        outline
            .lines
            .iter()
            .filter_map(|line| match line {
                Line::App(a) => Some((a.app.as_str(), a.presence)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_front_app_comes_first() {
        let board = Board::new(fixture_merged(), sample_contexts(), &Plan::default(), Some("Ghostty"));
        let running = vec!["Preview".to_string(), "Finder".to_string()];
        let out = Outline::new(&board, &Query::default(), &Filter::All, &BTreeSet::new(), &running, &[]);
        let order = app_order(&out);
        let names: Vec<&str> = order.iter().map(|(n, _)| *n).collect();
        assert_eq!(
            names,
            [
                "Ghostty", "zsh", "neovim", "fn layer", "macOS", "Raycast", "Finder", "Preview", "Notes", "SnapClip",
                "VS Code",
            ]
        );
        assert_eq!(order[0].1, Presence::InFront);
        assert_eq!(order[1].1, Presence::ActiveNow);
        assert_eq!(order[5].1, Presence::ActiveNow);
        assert_eq!(order[6].1, Presence::Running);
        assert_eq!(order[8].1, Presence::NotRunning);
    }

    #[test]
    fn inside_apps_are_active_only_in_a_host() {
        let board = Board::new(fixture_merged(), sample_contexts(), &Plan::default(), Some("Finder"));
        let out = Outline::new(&board, &Query::default(), &Filter::All, &BTreeSet::new(), &[], &[]);
        let order = app_order(&out);
        assert_eq!(order[0], ("Finder", Presence::InFront));
        let zsh = order.iter().find(|(n, _)| *n == "zsh").unwrap();
        assert_ne!(zsh.1, Presence::ActiveNow);
    }

    #[test]
    fn an_unknown_front_app_starts_with_what_is_everywhere() {
        let board = Board::new(
            fixture_merged(),
            sample_contexts(),
            &Plan::default(),
            Some("UnknownApp"),
        );
        let out = Outline::new(&board, &Query::default(), &Filter::All, &BTreeSet::new(), &[], &[]);
        let order = app_order(&out);
        assert_eq!(order[0], ("fn layer", Presence::ActiveNow));
        assert_eq!(order[1], ("macOS", Presence::ActiveNow));
        assert_eq!(order[2], ("Raycast", Presence::ActiveNow));
    }

    fn outline_for(board: &Board, query: &str, filter: &Filter) -> Outline {
        Outline::new(board, &Query::parse(query), filter, &BTreeSet::new(), &[], &[])
    }

    #[test]
    fn totals_follow_the_search() {
        let board = Board::new(fixture_merged(), sample_contexts(), &Plan::default(), Some("Ghostty"));
        let out = outline_for(&board, "ctrl r", &Filter::All);
        assert_eq!(out.results, 3);
        let total_counts: usize = out
            .lines
            .iter()
            .filter_map(|l| match l {
                Line::App(a) => Some(a.count),
                _ => None,
            })
            .sum();
        assert_eq!(total_counts, out.results);
    }

    #[test]
    fn a_collapsed_app_is_one_selectable_line() {
        let board = Board::new(fixture_merged(), sample_contexts(), &Plan::default(), Some("Ghostty"));
        let full = outline_for(&board, "", &Filter::All);
        let collapsed = BTreeSet::from(["Ghostty".to_string()]);
        let shut = Outline::new(&board, &Query::default(), &Filter::All, &collapsed, &[], &[]);
        assert_eq!(shut.results, full.results);
        assert!(shut.selectable(0));
        assert!(matches!(&shut.lines[0], Line::App(a) if a.app == "Ghostty" && a.collapsed));
        assert!(matches!(&shut.lines[1], Line::App(a) if a.app == "zsh"));
    }

    #[test]
    fn groups_come_after_ungrouped_rows() {
        let mut s1 = make("Ghostty", "A", "cmd a");
        s1.group = Some("Window".into());
        let s2 = make("Ghostty", "B", "cmd b");
        let mut s3 = make("Notes", "Only", "cmd c");
        s3.group = Some("Single".into());

        let board = Board::new(vec![s1, s2, s3], sample_contexts(), &Plan::default(), Some("Ghostty"));
        let out = outline_for(&board, "", &Filter::All);
        assert!(matches!(&out.lines[0], Line::App(a) if a.app == "Ghostty"));
        assert!(matches!(&out.lines[1], Line::Shortcut(1)));
        assert!(matches!(&out.lines[2], Line::Group(g) if g == "Window"));
        assert!(matches!(&out.lines[3], Line::Shortcut(0)));
        assert!(matches!(&out.lines[4], Line::App(a) if a.app == "Notes"));
        assert!(matches!(&out.lines[5], Line::Shortcut(2)));
    }

    #[test]
    fn only_modifiers_put_free_keys_first() {
        let board = Board::new(fixture_merged(), sample_contexts(), &Plan::default(), Some("Ghostty"));
        let out = outline_for(&board, "cmd+shift", &Filter::All);
        assert!(matches!(&out.lines[0], Line::FreeHeading { app } if app == "Ghostty"));
        assert!(matches!(&out.lines[1], Line::Free(ks) if !ks.is_empty() && ks.len() <= FREE_PER_LINE));

        let filtered = outline_for(&board, "cmd+shift", &Filter::App("Finder".into()));
        assert!(matches!(&filtered.lines[0], Line::FreeHeading { app } if app == "Finder"));
    }

    #[test]
    fn filters_by_status_and_app() {
        let board = Board::new(fixture_merged(), sample_contexts(), &Plan::default(), Some("Ghostty"));
        let by_app = outline_for(&board, "", &Filter::App("Finder".into()));
        assert_eq!(app_order(&by_app).len(), 1);
        assert_eq!(app_order(&by_app)[0].0, "Finder");

        let clashes = outline_for(&board, "", &Filter::Status(Status::ClashesHere));
        assert!(clashes.results > 0);
        for line in &clashes.lines {
            if let Line::Shortcut(idx) = line {
                assert!(board.entries()[*idx].has(Status::ClashesHere));
            }
        }
    }

    #[test]
    fn not_found_moves_show_in_planned() {
        let board = Board::new(fixture_merged(), sample_contexts(), &Plan::default(), Some("Ghostty"));
        let missing = vec![Move {
            app: "Ghostty".into(),
            name: "Gone Action".into(),
            from: Keys::parse("cmd+9").unwrap(),
            to: Keys::parse("opt+9").unwrap(),
        }];
        let all = Outline::new(&board, &Query::default(), &Filter::All, &BTreeSet::new(), &[], &missing);
        assert!(!all.lines.iter().any(|l| matches!(l, Line::NotFound(_))));

        let planned = Outline::new(
            &board,
            &Query::default(),
            &Filter::Status(Status::Planned),
            &BTreeSet::new(),
            &[],
            &missing,
        );
        assert!(
            planned
                .lines
                .iter()
                .any(|l| matches!(l, Line::NotFound(m) if m.name == "Gone Action"))
        );
        assert_eq!(planned.results, 1);
    }

    #[test]
    fn step_skips_headings_and_groups() {
        let board = Board::new(fixture_merged(), sample_contexts(), &Plan::default(), Some("Ghostty"));
        let out = Outline::new(&board, &Query::default(), &Filter::All, &BTreeSet::new(), &[], &[]);
        let mut cur = out.step(None, 1);
        assert!(cur.is_some());
        let mut visited = 0;
        while let Some(idx) = cur {
            assert!(out.selectable(idx), "step landed on non-selectable line {idx}");
            visited += 1;
            let next = out.step(Some(idx), 1);
            if next == cur {
                break;
            }
            cur = next;
        }
        assert_eq!(visited, out.results);
    }

    #[test]
    fn every_line_past_a_heading_finds_it() {
        let board = Board::new(fixture_merged(), sample_contexts(), &Plan::default(), Some("Ghostty"));
        let out = Outline::new(&board, &Query::default(), &Filter::All, &BTreeSet::new(), &[], &[]);
        for idx in 0..out.lines.len() {
            let h = out.heading_of(idx).expect("every line should have a heading");
            assert!(matches!(out.lines[h], Line::App(_) | Line::FreeHeading { .. }));
            assert!(h <= idx);
        }
    }
}
