//! The actions popover (⌘K): what can be done with the selected shortcut, the list, the plan and kbx.

use crate::catalog::Catalog;
use crate::ui::action_panel::{PanelPage, PanelRow, PanelSection};
use crate::ui::keycap::caps;

/// One action of the popover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutAction {
    /// Opens or closes the details.
    Details,
    /// Opens the move pane.
    Move,
    /// Copies the shortcut's keys.
    CopyKeys,
    /// Copies the shortcut's name.
    CopyName,
    /// Opens the file that defines the shortcut.
    OpenDefinition,
    /// Collapses the shortcut's app.
    Collapse,
    /// Collapses every app, or expands them when all are collapsed.
    CollapseAll,
    /// Copies the plan's change list.
    CopyChanges,
    /// Reads the sources again.
    Refresh,
    /// Opens the themes.
    Theme,
    /// Quits kbx.
    Quit,
}

/// What decides which actions apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent facts about the selection"
)]
pub struct ActionState {
    /// A shortcut is selected.
    pub shortcut: bool,
    /// It has a file.
    pub file: bool,
    /// The selected line's app is expanded, so it can be collapsed.
    pub app: bool,
    /// Every app shown is collapsed.
    pub all_collapsed: bool,
    /// How many moves are planned.
    pub planned: usize,
}

/// Action `id`'s row: its label and its keys from the catalog.
#[must_use]
pub fn action_row(catalog: &Catalog, id: &str) -> PanelRow {
    PanelRow {
        label: catalog.label(id).to_owned(),
        caps: catalog.actions.get(id).and_then(|a| a.keys.as_deref()).map(caps),
        ..PanelRow::default()
    }
}

/// The page for `state`, in the design's order, and each row's action.
#[must_use]
pub fn page(state: &ActionState, catalog: &Catalog) -> (PanelPage, Vec<ShortcutAction>) {
    use ShortcutAction as A;
    let keyed = |id: &str| action_row(catalog, id);
    let fixed = |id: &str, keys: &str| PanelRow {
        caps: Some(caps(keys)),
        ..keyed(id)
    };
    let collapse_all = PanelRow {
        caps: keyed("collapse-all").caps,
        ..keyed(if state.all_collapsed {
            "expand-all"
        } else {
            "collapse-all"
        })
    };
    let theme = PanelRow {
        label: catalog.panel.theme.clone(),
        submenu: true,
        ..PanelRow::default()
    };
    let groups: [Vec<(bool, PanelRow, A)>; 3] = [
        vec![
            (state.shortcut, fixed("details", "enter"), A::Details),
            (state.shortcut, keyed("move-shortcut"), A::Move),
            (state.shortcut, keyed("copy-keys"), A::CopyKeys),
            (state.shortcut, keyed("copy-name"), A::CopyName),
            (
                state.shortcut && state.file,
                keyed("open-definition"),
                A::OpenDefinition,
            ),
        ],
        vec![
            (state.app, keyed("collapse"), A::Collapse),
            (true, collapse_all, A::CollapseAll),
        ],
        vec![
            (state.planned > 0, keyed("copy-change-list"), A::CopyChanges),
            (true, keyed("refresh"), A::Refresh),
            (true, theme, A::Theme),
            (true, fixed("quit", "cmd-q"), A::Quit),
        ],
    ];

    let mut actions = Vec::new();
    let sections = groups
        .into_iter()
        .map(|group| PanelSection {
            label: None,
            rows: group
                .into_iter()
                .filter(|(applies, ..)| *applies)
                .map(|(_, row, action)| {
                    actions.push(action);
                    row
                })
                .collect(),
        })
        .filter(|section| !section.rows.is_empty())
        .collect();
    let page = PanelPage {
        crumb: None,
        sections,
        searchable: true,
    };
    (page, actions)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(state: &ActionState) -> Vec<String> {
        let (page, actions) = page(state, &Catalog::default());
        let labels: Vec<String> = page
            .sections
            .into_iter()
            .flat_map(|s| s.rows)
            .map(|r| r.label)
            .collect();
        assert_eq!(labels.len(), actions.len());
        labels
    }

    const ALL: ActionState = ActionState {
        shortcut: true,
        file: true,
        app: true,
        all_collapsed: false,
        planned: 1,
    };

    #[test]
    fn lists_the_actions_in_the_specs_order() {
        assert_eq!(
            labels(&ALL),
            [
                "Details",
                "Move…",
                "Copy Keys",
                "Copy Name",
                "Open Where Defined",
                "Collapse",
                "Collapse All",
                "Copy Change List",
                "Refresh",
                "Theme…",
                "Quit"
            ]
        );
    }

    #[test]
    fn open_where_defined_needs_a_file() {
        let labels = labels(&ActionState { file: false, ..ALL });
        assert!(!labels.contains(&"Open Where Defined".to_owned()), "{labels:?}");
    }

    #[test]
    fn copy_change_list_needs_a_plan() {
        let labels = labels(&ActionState { planned: 0, ..ALL });
        assert!(!labels.contains(&"Copy Change List".to_owned()), "{labels:?}");
    }

    #[test]
    fn a_collapsed_list_offers_to_expand() {
        let state = ActionState {
            all_collapsed: true,
            ..ActionState::default()
        };
        assert_eq!(labels(&state), ["Expand All", "Refresh", "Theme…", "Quit"]);
    }
}
