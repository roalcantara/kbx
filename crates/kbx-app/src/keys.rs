//! The commands as typed Actions, and their key bindings: the catalog's keys, plus Esc, ⌘Q and the arrows.
//!
//! One logical command is one Action. The palette, its key binding and any other entry point
//! dispatch the same Action, so their label, shortcut and result cannot drift apart.

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::base::actions::Confirm;
use gpui_kit::component::input::{MoveDown, MovePageDown, MovePageUp, MoveToEnd, MoveToStart, MoveUp};

use gpui_kit::{
    Action, App, Context, Div, InteractiveElement as _, KeyBinding, KeyBindingContextPredicate, Window, actions,
};

use crate::catalog::Catalog;

/// A navigation key, the same on every surface (close-out D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    /// ↑: a row up, or a line up.
    Up,
    /// ↓.
    Down,
    /// ⌘↑: the first row, or the top.
    First,
    /// ⌘↓: the last row, or the bottom.
    Last,
    /// Page Up.
    PageUp,
    /// Page Down.
    PageDown,
}

/// The key context of the shortcuts panel; every shortcuts binding applies inside it.
pub const SHORTCUTS_CONTEXT: &str = "Shortcuts";

/// The key context of the search panel; every binding below applies inside it.
pub const CONTEXT: &str = "Search";

/// Added to [`CONTEXT`] while the detail screen shows.
pub const DETAIL_CONTEXT: &str = "Detail";

/// Added to [`CONTEXT`] while a refresh screen shows.
pub const REFRESH_CONTEXT: &str = "Refresh";

/// Added to [`CONTEXT`] on the report and its detail: the report-only keys (Copy Location, Copy Error, Reveal).
pub const REPORT_CONTEXT: &str = "Report";

/// The action panel's own key context: it holds the keyboard on the submenus (More…, Links…),
/// which have no search field, so ↵, Esc and the arrows still reach the panel there.
pub const PANEL_CONTEXT: &str = "ActionPanel";

actions!(
    kbx,
    [
        /// Open the action palette for the selected entry.
        OpenActions,
        /// Open the type and tag filter.
        OpenFilter,
        /// Run the selected entry's primary action.
        RunPrimary,
        /// Run the selected entry's secondary action.
        RunSecondary,
        /// The screen's ↵ (its catalog key `enter`).
        ScreenEnter,
        /// The screen's ⌘↵.
        ScreenCmdEnter,
        /// The screen's ⇧⌘↵.
        ScreenShiftCmdEnter,
        /// Open the selected entry's source file.
        OpenSourceFile,
        /// Copy the selected entry's source file path, absolute.
        CopyPath,
        /// Rebuild the index from the source files.
        Rebuild,
        /// Open the preferences file.
        OpenPreferences,
        /// Leave the current screen: back to the list, or hide the panel.
        Back,
        /// Quit the app: it has no Dock icon or menu bar to quit it from.
        Quit,
        /// Show the split pane (list); nothing on the detail screen (D20).
        ShowDetails,
        /// Hide the split pane (list); nothing on the detail screen (D20).
        HideDetails,
        /// Switch the window between its compact and expanded sizes.
        ToggleWindowSize,
        /// Open the selected entry's detail screen (Return in the list, which the query field
        /// reports; no binding of its own).
        OpenDetail,
        /// Run row 1's primary action (list) or open link 1 (detail screen).
        RunRow1,
        /// Row or link 2.
        RunRow2,
        /// Row or link 3.
        RunRow3,
        /// Row or link 4.
        RunRow4,
        /// Row or link 5.
        RunRow5,
        /// Row or link 6.
        RunRow6,
        /// Row or link 7.
        RunRow7,
        /// Row or link 8.
        RunRow8,
        /// Row or link 9.
        RunRow9,
        /// Copy the selected report row's location.
        CopyLocation,
        /// Copy the selected report row's error.
        CopyError,
        /// Show the selected report row's file in Finder.
        RevealFile,
        /// Page up through a list or a detail pane.
        PageUp,
        /// Page down through a list or a detail pane.
        PageDown,
        /// The next report row.
        NextRow,
        /// The previous report row.
        PreviousRow,
        /// The last report row.
        LastRow,
        /// The first report row.
        FirstRow,
        /// Move the keys between a split's list and its pane.
        TogglePane,
        /// Collapse or expand the selected shortcut's app.
        Collapse,
        /// Collapse all shown apps, or expand them all if all are collapsed.
        CollapseAll,
        /// Open the move pane for the selected shortcut.
        MoveShortcut,
        /// Remove the selected planned move (only in the Planned filter).
        RemoveMove,
    ]
);

/// The panel's key bindings: every keyed action of the catalog, then the keys kbx fixes (Esc, ⌘Q,
/// the arrows, Return on the detail screen).
#[must_use]
pub fn key_bindings(catalog: &Catalog, cx: &App) -> Vec<KeyBinding> {
    let context = Some(CONTEXT);
    let mut bindings: Vec<KeyBinding> = catalog
        .actions
        .iter()
        .filter_map(|(id, action)| Some((id.as_str(), action.keys.as_deref()?)))
        .filter_map(|(id, keys)| {
            let entries: Vec<(Box<dyn Action>, &str)> = match id {
                "actions" => vec![
                    (Box::new(OpenActions), CONTEXT),
                    (Box::new(OpenActions), SHORTCUTS_CONTEXT),
                ],
                "filter" => vec![
                    (Box::new(OpenFilter), CONTEXT),
                    (Box::new(OpenFilter), SHORTCUTS_CONTEXT),
                ],
                "resize" => vec![(Box::new(ToggleWindowSize), CONTEXT)],
                "edit" => vec![(Box::new(OpenSourceFile), CONTEXT)],
                "refresh" => vec![(Box::new(Rebuild), CONTEXT), (Box::new(Rebuild), SHORTCUTS_CONTEXT)],
                "configure" => vec![(Box::new(OpenPreferences), CONTEXT)],
                "copy-path" => vec![(Box::new(CopyPath), CONTEXT)],
                "copy-location" => vec![(Box::new(CopyLocation), REPORT_CONTEXT)],
                "copy-error" => vec![(Box::new(CopyError), REPORT_CONTEXT)],
                "reveal" => vec![(Box::new(RevealFile), REPORT_CONTEXT)],
                "collapse" => vec![(Box::new(Collapse), SHORTCUTS_CONTEXT)],
                "collapse-all" => vec![(Box::new(CollapseAll), SHORTCUTS_CONTEXT)],
                "move-shortcut" => vec![(Box::new(MoveShortcut), SHORTCUTS_CONTEXT)],
                _ => return None,
            };
            Some(
                entries
                    .into_iter()
                    .filter_map(|(action, ctx)| {
                        let pred = KeyBindingContextPredicate::parse(ctx).ok().map(Rc::new);
                        // The catalog keeps only keys that parse, so none is lost here.
                        KeyBinding::load(keys, action, pred, false, None, cx).ok()
                    })
                    .collect::<Vec<_>>(),
            )
        })
        .flatten()
        .collect();
    bindings.extend([
        // The list's ↵ and ⌘↵ come from the query field (it reports Enter, then propagates it), so
        // the ladder is bound here only where no text field has the keyboard: the detail screen.
        KeyBinding::new("enter", ScreenEnter, Some(DETAIL_CONTEXT)),
        KeyBinding::new("cmd-enter", ScreenCmdEnter, Some(DETAIL_CONTEXT)),
        KeyBinding::new("enter", ScreenEnter, Some(REFRESH_CONTEXT)),
        KeyBinding::new("cmd-enter", ScreenCmdEnter, Some(REFRESH_CONTEXT)),
        // The query field does not bind ⇧⌘↵, so it reaches the panel everywhere.
        KeyBinding::new("shift-cmd-enter", ScreenShiftCmdEnter, context),
        KeyBinding::new("escape", Back, context),
        KeyBinding::new("cmd-q", Quit, context),
        // → and ← reach these only where no text field takes them first: the detail screen. In
        // the list the query field binds them deeper, so `SearchView` captures them there and
        // acts only with the caret at the query's end (`caret_at_end`).
        KeyBinding::new("right", ShowDetails, context),
        KeyBinding::new("left", HideDetails, context),
        // One navigation-key model (close-out D2): the same six keys on every surface; `SearchView::nav` sends each
        // to its owner. The text fields capture them first (`search_view/header.rs`, `panel.rs`).
        KeyBinding::new("up", PreviousRow, context),
        KeyBinding::new("down", NextRow, context),
        KeyBinding::new("cmd-up", FirstRow, context),
        KeyBinding::new("cmd-down", LastRow, context),
        KeyBinding::new("pageup", PageUp, context),
        KeyBinding::new("pagedown", PageDown, context),
        // ⌘1–⌘9: row n's primary action in the list; link n on the detail screen (R7).
        // ⇥ / ⇧⇥: the keys between a split's list and its pane (close-out D3); the query field captures them first.
        KeyBinding::new("tab", TogglePane, context),
        KeyBinding::new("shift-tab", TogglePane, context),
        KeyBinding::new("cmd-1", RunRow1, context),
        KeyBinding::new("cmd-2", RunRow2, context),
        KeyBinding::new("cmd-3", RunRow3, context),
        KeyBinding::new("cmd-4", RunRow4, context),
        KeyBinding::new("cmd-5", RunRow5, context),
        KeyBinding::new("cmd-6", RunRow6, context),
        KeyBinding::new("cmd-7", RunRow7, context),
        KeyBinding::new("cmd-8", RunRow8, context),
        KeyBinding::new("cmd-9", RunRow9, context),
        // The action panel's own keys (D9), so ↵, ⌘↵, Esc and the arrows reach it on the
        // submenus too, where the search field (and its input context) is gone.
        KeyBinding::new("enter", Confirm { secondary: false }, Some(PANEL_CONTEXT)),
        KeyBinding::new("cmd-enter", Confirm { secondary: true }, Some(PANEL_CONTEXT)),
        KeyBinding::new("shift-cmd-enter", ScreenShiftCmdEnter, Some(PANEL_CONTEXT)),
        KeyBinding::new("escape", Back, Some(PANEL_CONTEXT)),
        // Shortcuts panel fixed bindings.
        KeyBinding::new("enter", ScreenEnter, Some(SHORTCUTS_CONTEXT)),
        KeyBinding::new("cmd-enter", ScreenCmdEnter, Some(SHORTCUTS_CONTEXT)),
        KeyBinding::new("cmd-backspace", RemoveMove, Some(SHORTCUTS_CONTEXT)),
        KeyBinding::new("escape", Back, Some(SHORTCUTS_CONTEXT)),
        KeyBinding::new("cmd-q", Quit, Some(SHORTCUTS_CONTEXT)),
        KeyBinding::new("up", PreviousRow, Some(SHORTCUTS_CONTEXT)),
        KeyBinding::new("down", NextRow, Some(SHORTCUTS_CONTEXT)),
        KeyBinding::new("cmd-up", FirstRow, Some(SHORTCUTS_CONTEXT)),
        KeyBinding::new("cmd-down", LastRow, Some(SHORTCUTS_CONTEXT)),
        KeyBinding::new("pageup", PageUp, Some(SHORTCUTS_CONTEXT)),
        KeyBinding::new("pagedown", PageDown, Some(SHORTCUTS_CONTEXT)),
    ]);
    bindings
}

/// Captures a text field's vertical/page/end caret actions and routes them to `on_nav`.
#[must_use]
pub fn capture_nav<V: 'static>(
    el: Div,
    cx: &mut Context<V>,
    on_nav: impl Fn(&mut V, Nav, &mut Window, &mut Context<V>) + Copy + 'static,
) -> Div {
    el.capture_action(cx.listener(move |this, _: &MoveUp, w, cx| {
        on_nav(this, Nav::Up, w, cx);
        cx.stop_propagation();
    }))
    .capture_action(cx.listener(move |this, _: &MoveDown, w, cx| {
        on_nav(this, Nav::Down, w, cx);
        cx.stop_propagation();
    }))
    .capture_action(cx.listener(move |this, _: &MoveToStart, w, cx| {
        on_nav(this, Nav::First, w, cx);
        cx.stop_propagation();
    }))
    .capture_action(cx.listener(move |this, _: &MoveToEnd, w, cx| {
        on_nav(this, Nav::Last, w, cx);
        cx.stop_propagation();
    }))
    .capture_action(cx.listener(move |this, _: &MovePageUp, w, cx| {
        on_nav(this, Nav::PageUp, w, cx);
        cx.stop_propagation();
    }))
    .capture_action(cx.listener(move |this, _: &MovePageDown, w, cx| {
        on_nav(this, Nav::PageDown, w, cx);
        cx.stop_propagation();
    }))
}

/// Attaches the six navigation actions and `Quit` to a root panel element.
#[must_use]
pub fn bind_nav<V: 'static>(
    el: Div,
    cx: &mut Context<V>,
    on_nav: impl Fn(&mut V, Nav, &mut Window, &mut Context<V>) + Copy + 'static,
) -> Div {
    let bind = |el: Div, dir: Nav| match dir {
        Nav::Up => el.on_action(cx.listener(move |t, _: &PreviousRow, w, cx| on_nav(t, dir, w, cx))),
        Nav::Down => el.on_action(cx.listener(move |t, _: &NextRow, w, cx| on_nav(t, dir, w, cx))),
        Nav::First => el.on_action(cx.listener(move |t, _: &FirstRow, w, cx| on_nav(t, dir, w, cx))),
        Nav::Last => el.on_action(cx.listener(move |t, _: &LastRow, w, cx| on_nav(t, dir, w, cx))),
        Nav::PageUp => el.on_action(cx.listener(move |t, _: &PageUp, w, cx| on_nav(t, dir, w, cx))),
        Nav::PageDown => el.on_action(cx.listener(move |t, _: &PageDown, w, cx| on_nav(t, dir, w, cx))),
    };
    [Nav::Up, Nav::Down, Nav::First, Nav::Last, Nav::PageUp, Nav::PageDown]
        .into_iter()
        .fold(el, bind)
        .on_action(|_: &Quit, _, cx| cx.quit())
}

/// Whether → and ← act on the split pane rather than the caret: nothing selected, and the caret
/// after the query's last character, where typing leaves it.
#[must_use]
pub fn caret_at_end(cursor: usize, selection: Range<usize>, len: usize) -> bool {
    selection.is_empty() && cursor == len
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AsKeystroke as _, OperatingSystem, TestAppContext};

    use super::*;

    #[gpui_kit::test]
    fn binds_the_catalog_keys_and_the_fixed_ones(cx: &mut TestAppContext) {
        let bindings = cx.read(|cx| key_bindings(&Catalog::default(), cx));
        assert_eq!(bindings.len(), 57);
    }

    #[gpui_kit::test]
    fn follows_an_overridden_key(cx: &mut TestAppContext) {
        let (catalog, _) = Catalog::load(&toml::from_str("[actions.resize]\nkeys = \"cmd-shift-m\"\n").unwrap());
        let keys: Vec<String> = cx
            .read(|cx| key_bindings(&catalog, cx))
            .iter()
            .flat_map(|binding| {
                binding
                    .keystrokes()
                    .iter()
                    .map(|k| k.as_keystroke().unparse(OperatingSystem::Mac))
            })
            .collect();
        assert!(keys.iter().any(|k| k == "cmd-shift-m"), "{keys:?}");
        assert!(!keys.iter().any(|k| k == "cmd-shift-f"), "{keys:?}");
    }

    #[test]
    fn acts_on_the_pane_only_with_the_caret_at_the_end_and_nothing_selected() {
        assert!(caret_at_end(7, 7..7, 7));
        assert!(caret_at_end(0, 0..0, 0));
        assert!(!caret_at_end(3, 3..3, 7));
        assert!(!caret_at_end(7, 2..7, 7));
    }

    #[gpui_kit::test]
    fn binds_the_report_only_actions_in_the_report_alone(cx: &mut TestAppContext) {
        let catalog = Catalog::default();
        for (id, action) in [
            ("copy-location", "CopyLocation"),
            ("copy-error", "CopyError"),
            ("reveal", "RevealFile"),
        ] {
            let keys = catalog.actions[id].keys.clone().unwrap();
            let binding = cx
                .read(|cx| key_bindings(&catalog, cx))
                .into_iter()
                .find(|b| b.action().name().ends_with(action))
                .unwrap_or_else(|| panic!("{id} is bound"));
            assert_eq!(
                binding.predicate().map(|p| p.to_string()).as_deref(),
                Some(REPORT_CONTEXT),
                "{id} ({keys}) acts only on the report"
            );
        }
    }
}
