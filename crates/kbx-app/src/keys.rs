//! The commands as typed Actions, and their key bindings: the catalog's keys, plus Esc, ⌘Q and the arrows.
//!
//! One logical command is one Action. The palette, its key binding and any other entry point
//! dispatch the same Action, so their label, shortcut and result cannot drift apart.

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

/// The key context of the shortcuts panel; every binding below but the action panel's applies inside it.
pub const SHORTCUTS_CONTEXT: &str = "Shortcuts";

/// The action panel's own key context: it holds the keyboard on the themes, which have no search field, so ↵, Esc and
/// the arrows still reach the panel there.
pub const PANEL_CONTEXT: &str = "ActionPanel";

actions!(
    kbx,
    [
        /// Open the actions.
        OpenActions,
        /// Open the filter.
        OpenFilter,
        /// The screen's ↵ (its catalog key `enter`).
        ScreenEnter,
        /// The screen's ⌘↵.
        ScreenCmdEnter,
        /// The screen's ⌘⌫.
        ScreenCmdBackspace,
        /// Read the sources again.
        Rebuild,
        /// Leave what is open, or hide the panel.
        Back,
        /// Quit the app: it has no Dock icon or menu bar to quit it from.
        Quit,
        /// Page up through the list.
        PageUp,
        /// Page down through the list.
        PageDown,
        /// The next row.
        NextRow,
        /// The previous row.
        PreviousRow,
        /// The last row.
        LastRow,
        /// The first row.
        FirstRow,
        /// Collapse the selected line's app.
        Collapse,
        /// Expand the selected line's app.
        Expand,
        /// Collapse all shown apps, or expand them all if all are collapsed.
        CollapseAll,
        /// Open the move pane for the selected shortcut.
        MoveShortcut,
    ]
);

/// The panel's key bindings: every keyed action of the catalog, then the keys kbx fixes (Esc, ⌘Q,
/// the arrows, and the keys the screens map).
#[must_use]
pub fn key_bindings(catalog: &Catalog, cx: &App) -> Vec<KeyBinding> {
    let context = Some(SHORTCUTS_CONTEXT);
    let anywhere = KeyBindingContextPredicate::parse(SHORTCUTS_CONTEXT).ok().map(Rc::new);
    // These go before a text field's own use of the key, and leave it to the field when they do not apply.
    let over_text = KeyBindingContextPredicate::parse(&format!("{SHORTCUTS_CONTEXT} > Input"))
        .ok()
        .map(Rc::new);
    let mut bindings: Vec<KeyBinding> = catalog
        .actions
        .iter()
        .filter_map(|(id, action)| Some((id.as_str(), action.keys.as_deref()?)))
        .filter_map(|(id, keys)| {
            let action: Box<dyn Action> = match id {
                "actions" => Box::new(OpenActions),
                "filter" => Box::new(OpenFilter),
                "refresh" => Box::new(Rebuild),
                "collapse" => Box::new(Collapse),
                "collapse-all" => Box::new(CollapseAll),
                "expand" => Box::new(Expand),
                "move-shortcut" => Box::new(MoveShortcut),
                _ => return None,
            };
            let folds = matches!(id, "collapse" | "collapse-all" | "expand");
            Some((keys, action, folds))
        })
        .flat_map(|(keys, action, folds)| {
            let contexts = [Some(&anywhere), folds.then_some(&over_text)];
            let spellings = [Some(keys.to_owned()), as_reported(keys)];
            let mut loaded = Vec::new();
            for context in contexts.into_iter().flatten() {
                for keys in spellings.iter().flatten() {
                    // The catalog keeps only keys that parse, so none is lost here.
                    loaded.extend(KeyBinding::load(
                        keys,
                        action.boxed_clone(),
                        context.clone(),
                        false,
                        None,
                        cx,
                    ));
                }
            }
            loaded
        })
        .collect();
    bindings.extend([
        KeyBinding::new("enter", ScreenEnter, context),
        KeyBinding::new("cmd-enter", ScreenCmdEnter, context),
        KeyBinding::new("cmd-backspace", ScreenCmdBackspace, context),
        KeyBinding::new("escape", Back, context),
        KeyBinding::new("cmd-q", Quit, context),
        KeyBinding::new("up", PreviousRow, context),
        KeyBinding::new("down", NextRow, context),
        KeyBinding::new("cmd-up", FirstRow, context),
        KeyBinding::new("cmd-down", LastRow, context),
        KeyBinding::new("pageup", PageUp, context),
        KeyBinding::new("pagedown", PageDown, context),
        // The action panel's own keys, so ↵, ⌘↵ and Esc reach it on the themes too, where the search field (and its
        // input context) is gone.
        KeyBinding::new("enter", Confirm { secondary: false }, Some(PANEL_CONTEXT)),
        KeyBinding::new("cmd-enter", Confirm { secondary: true }, Some(PANEL_CONTEXT)),
        KeyBinding::new("escape", Back, Some(PANEL_CONTEXT)),
    ]);
    bindings
}

/// `keys` as macOS reports them when they differ: ⇧ with a key that is not a letter arrives as the character it types,
/// without the ⇧ (`shift-cmd-.` as `cmd->`).
fn as_reported(keys: &str) -> Option<String> {
    let reported = |stroke: &str| {
        let (mods, key) = match stroke.strip_suffix("--") {
            Some(mods) => (mods, "-"),
            None => stroke.rsplit_once('-')?,
        };
        let typed = kbx_domain::keys::with_shift(key)?;
        let held: Vec<&str> = mods.split('-').filter(|held| *held != "shift").collect();
        let has_shift = held.len() < mods.split('-').count();
        has_shift.then(|| held.into_iter().fold(String::new(), |all, one| all + one + "-") + &typed.to_string())
    };
    let strokes: Vec<&str> = keys.split_whitespace().collect();
    let changed: Vec<Option<String>> = strokes.iter().map(|stroke| reported(stroke)).collect();
    changed.iter().any(Option::is_some).then(|| {
        let all: Vec<String> = changed
            .into_iter()
            .zip(strokes)
            .map(|(new, old)| new.unwrap_or_else(|| old.to_owned()))
            .collect();
        all.join(" ")
    })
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

/// Attaches the six navigation actions to a root panel element.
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
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AsKeystroke as _, OperatingSystem, TestAppContext};

    use super::*;

    #[gpui_kit::test]
    fn binds_the_catalog_keys_and_the_fixed_ones(cx: &mut TestAppContext) {
        let bindings = cx.read(|cx| key_bindings(&Catalog::default(), cx));
        assert_eq!(
            bindings.len(),
            24,
            "seven of the catalog, three of them over text too, fourteen fixed"
        );
    }

    #[test]
    fn a_shifted_key_is_bound_as_macos_reports_it() {
        for (keys, want) in [
            ("shift-cmd-.", Some("cmd->")),
            ("cmd-shift--", Some("cmd-_")),
            ("cmd-k shift-1", Some("cmd-k !")),
            ("shift-cmd-m", None),
            ("cmd-.", None),
            ("f5", None),
        ] {
            assert_eq!(as_reported(keys).as_deref(), want, "{keys}");
        }
    }

    #[gpui_kit::test]
    fn follows_an_overridden_key(cx: &mut TestAppContext) {
        let (catalog, _) = Catalog::load(&toml::from_str("[actions.refresh]\nkeys = \"cmd-shift-m\"\n").unwrap());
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
        assert!(!keys.iter().any(|k| k == "cmd-r"), "{keys:?}");
    }
}
