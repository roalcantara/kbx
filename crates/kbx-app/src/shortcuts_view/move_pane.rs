//! Planning a move (⌘E): the pane that reads the new keys, says what they clash with and offers free ones.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement as _, Keystroke, KeystrokeEvent, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, TestSupportExt as _, Window, div,
};
use kbx_domain::board::{Board, Status, Use, Verdict};
use kbx_domain::find::Query;
use kbx_domain::keys::{Chord, Keys, Mods, cap_label};
use kbx_domain::outline::{Filter, Line};
use kbx_domain::plan::{Move, Plan};
use kbx_domain::shortcut::Shortcut;

use super::details::{Section, pane_shell, section_title, use_sections};
use super::{Kept, Overlay, Pane, ShortcutsView};
use crate::catalog::{Messages, fill};
use crate::keys::MoveShortcut;
use crate::ui::action_panel::focus_later;
use crate::ui::design::{TextRoleExt as _, design, pt};
use crate::ui::shortcut_row::{cap_runs, caps};

/// The modifier sets offered after the shortcut's own.
const OFFERED: [Mods; 4] = [
    Mods::CTRL.union(Mods::OPT),
    Mods::OPT.union(Mods::CMD),
    Mods::CTRL.union(Mods::CMD),
    Mods::OPT.union(Mods::SHIFT),
];
/// At most this many modifier sets, and this many free keys in each: one row of the pane.
const SETS: usize = 4;
const KEYS_PER_SET: usize = 8;

/// A move being planned.
#[derive(Debug)]
pub struct MovePane {
    /// The shortcut's index in the board.
    pub entry: usize,
    /// What was typed.
    pub text: String,
    /// The new keys, once pressed or typed.
    pub keys: Option<Keys>,
    /// What else uses the new keys.
    pub uses: Vec<Use>,
    /// Free keys to choose from.
    pub free: Vec<Keys>,
    /// The shortcut as its source gives it, to find it again after a refresh.
    shortcut: Shortcut,
    /// The pane to go back to.
    before: Pane,
    /// Takes every key while the pane is open.
    _keys: Subscription,
}

/// The keys of a pressed combination, from its modifiers and key and never from the character it types, so ⌥M is
/// `opt+m` on every layout.
#[must_use]
pub fn keys_from(keystroke: &Keystroke) -> Option<Keys> {
    let key = match keystroke.key.as_str() {
        "delete" => "forwarddelete",
        "+" => "plus",
        key => key,
    };
    let parsed = Keys::parse(key).ok()?;
    let [chord] = parsed.chords() else { return None };
    let m = &keystroke.modifiers;
    let mods = [
        (m.function, Mods::FN),
        (m.control, Mods::CTRL),
        (m.alt, Mods::OPT),
        (m.shift, Mods::SHIFT),
        (m.platform, Mods::CMD),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .fold(chord.mods, |mods, (_, one)| mods.union(one));
    Keys::from_chords(vec![Chord {
        mods,
        key: chord.key.clone(),
    }])
    .ok()
}

/// Free keys for the shortcut: its own modifiers first, then the usual ones. A row for ten spaces has none, because
/// its digits stay.
fn free_keys(board: &Board, entry: usize) -> Vec<Keys> {
    let shortcut = &board.entries()[entry].shortcut;
    if shortcut.keys.expand().len() > 1 {
        return Vec::new();
    }
    let mut sets: Vec<Mods> = Vec::new();
    for mods in shortcut.keys.chords().iter().take(1).map(|c| c.mods).chain(OFFERED) {
        if !mods.is_empty() && !sets.contains(&mods) {
            sets.push(mods);
        }
    }
    sets.into_iter()
        .take(SETS)
        .flat_map(|mods| {
            board
                .free(&shortcut.app, mods)
                .into_iter()
                // A system-wide shortcut meets more than its own app's shortcuts.
                .filter(|keys| is_free(&board.uses_of(entry, keys)))
                .take(KEYS_PER_SET)
        })
        .collect()
}

fn is_free(uses: &[Use]) -> bool {
    uses.iter().all(|u| u.verdict == Verdict::NeverTogether)
}

impl MovePane {
    fn set_keys(&mut self, keys: Option<Keys>, board: &Board) {
        self.keys = keys.map(|keys| Plan::target_keys(&self.shortcut.keys, keys));
        self.uses = self
            .keys
            .as_ref()
            .map_or_default(|keys| board.uses_of(self.entry, keys));
    }
}

impl ShortcutsView {
    /// The move being planned, if any.
    #[must_use]
    pub fn moving(&self) -> Option<&MovePane> {
        self.moving.as_ref()
    }

    /// Opens the move pane for the selected shortcut.
    pub(super) fn start_move(&mut self, _: &MoveShortcut, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Line::Shortcut(entry)) = self.selected.and_then(|ix| self.outline.lines.get(ix)) else {
            return;
        };
        let entry = *entry;
        self.show_overlay(Overlay::None, window, cx);
        let view = cx.entity().downgrade();
        // Before the key bindings, so kbx's own keys (⌘R, ⌘Q…) are read like any other.
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            cx.stop_propagation();
            let _ = view.update(cx, |this, cx| this.move_key(event, window, cx));
        });
        self.moving = Some(MovePane {
            entry,
            text: String::new(),
            keys: None,
            uses: Vec::new(),
            free: free_keys(&self.board, entry),
            shortcut: self.board.entries()[entry].shortcut.clone(),
            before: self.pane,
            _keys: keys,
        });
        self.pane = Pane::Move;
        cx.notify();
    }

    fn move_key(&mut self, event: &KeystrokeEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(moving) = &mut self.moving else { return };
        let stroke = &event.keystroke;
        let m = &stroke.modifiers;
        let function_key = stroke.key.len() > 1 && stroke.key.starts_with('f');
        if m.platform || m.control || m.alt || m.function || function_key {
            if let Some(keys) = keys_from(stroke) {
                moving.text.clear();
                moving.set_keys(Some(keys), &self.board);
            }
        } else {
            match stroke.key.as_str() {
                key @ ("escape" | "enter") if !m.shift => return self.screen_key(key, window, cx),
                "backspace" => {
                    moving.text.pop();
                }
                _ => match &stroke.key_char {
                    Some(typed) if !typed.chars().any(char::is_control) => moving.text.push_str(typed),
                    _ => return,
                },
            }
            let keys = Keys::parse(&moving.text).ok();
            moving.set_keys(keys, &self.board);
        }
        cx.notify();
    }

    /// Takes `keys` as the new ones, as if pressed.
    fn choose_keys(&mut self, keys: Keys, cx: &mut Context<Self>) {
        if let Some(moving) = &mut self.moving {
            moving.text.clear();
            moving.set_keys(Some(keys), &self.board);
            cx.notify();
        }
    }

    /// Closes the move pane without planning anything.
    pub(super) fn close_move(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(moving) = self.moving.take() {
            self.pane = moving.before;
            focus_later(&self.query_input, window, cx);
            cx.notify();
        }
    }

    /// Adds the move to the plan, once there are new keys, and shows the shortcut's details.
    pub(super) fn plan_move(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(keys) = self.moving.as_ref().and_then(|moving| moving.keys.clone()) else {
            return;
        };
        let Some(moving) = self.moving.take() else { return };
        self.plan.set(&moving.shortcut, keys);
        self.pane = Pane::Details;
        focus_later(&self.query_input, window, cx);
        self.plan_changed(
            Some(Kept::Shortcut {
                app: moving.shortcut.app,
                name: moving.shortcut.name,
                keys: moving.shortcut.keys,
            }),
            window,
            cx,
        );
    }

    /// Removes the selected move from the plan (⌘⌫ in the Planned filter).
    pub(super) fn remove_selected_move(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.filter != Filter::Status(Status::Planned) {
            return;
        }
        let planned: Option<Move> = match self.selected.and_then(|ix| self.outline.lines.get(ix)) {
            Some(Line::Shortcut(entry)) => {
                let shortcut = &self.board.entries()[*entry].shortcut;
                self.plan.moves().iter().find(|m| m.matches(shortcut)).cloned()
            }
            Some(Line::NotFound(planned)) => Some(planned.clone()),
            _ => None,
        };
        let Some(planned) = planned else { return };
        let line = self.selected;
        self.plan.remove(&planned);
        self.plan_changed(None, window, cx);
        self.selected = self.outline.step(line, 0);
    }

    /// Drops the moves the sources show as made.
    pub(super) fn settle_plan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.plan.clone();
        self.plan.settle(&self.shortcuts());
        if self.plan != before {
            self.plan_changed(self.selection_anchor(), window, cx);
        }
    }

    /// Saves the plan and shows everything as it now stands, with `keep` selected.
    fn plan_changed(&mut self, keep: Option<Kept>, window: &mut Window, cx: &mut Context<Self>) {
        self.save_plan(window, cx);
        self.rebuild_with_seen(None);
        self.rebuild_outline();
        self.restore_selection(keep);
        cx.notify();
    }

    /// Writes plan.json, saying so when it cannot; the plan stays on screen.
    pub(super) fn save_plan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let file = self.config.plan_file();
        if let Err(error) = self.plan.save(&file) {
            let notice = fill(
                &self.catalog.messages.plan_save_failed,
                &[("file", &file.display().to_string()), ("error", &error.to_string())],
            );
            self.notify(notice, window, cx);
        }
    }

    /// Finds the shortcut being moved in a new board; the pane closes if it is gone.
    pub(super) fn follow_move(&mut self) {
        let Some(mut moving) = self.moving.take() else { return };
        let same = |s: &Shortcut| {
            s.app == moving.shortcut.app && s.name == moving.shortcut.name && s.keys == moving.shortcut.keys
        };
        let Some(entry) = self.board.entries().iter().position(|e| same(&e.shortcut)) else {
            self.pane = moving.before;
            return;
        };
        moving.entry = entry;
        moving.free = free_keys(&self.board, entry);
        let keys = moving.keys.take();
        moving.set_keys(keys, &self.board);
        self.moving = Some(moving);
    }

    /// What the pane says about the new keys: free, or what else uses them.
    #[must_use]
    pub fn move_sections(&self) -> Vec<Section> {
        let Some(moving) = self.moving.as_ref().filter(|moving| moving.keys.is_some()) else {
            return Vec::new();
        };
        let m = &self.catalog.messages;
        let mut sections = Vec::new();
        if is_free(&moving.uses) {
            sections.push(Section {
                icon: None,
                title: m.move_free.clone(),
                lines: vec![fill(&m.move_free_text, &[("app", &moving.shortcut.app)])],
            });
        }
        sections.extend(use_sections(&self.board, moving.entry, &moving.uses, m));
        sections
    }

    pub(super) fn render_move_pane(&self, moving: &MovePane, cx: &mut Context<Self>) -> AnyElement {
        let d = design();
        let colors = &d.colors;
        let m = &self.catalog.messages;
        let faint = |text: String| {
            div()
                .text_role(&d.typography.roles.body)
                .text_color(colors.faint)
                .child(text)
        };
        let to = match (&moving.keys, moving.text.is_empty()) {
            (Some(keys), _) => caps(&cap_runs(keys, &Query::default()), false),
            (None, true) => faint(m.move_prompt.clone()),
            (None, false) => faint(moving.text.clone()),
        };
        let keys = h_flex()
            .flex_wrap()
            .items_center()
            .gap(pt(d.spacing.row.tags_gap))
            .child(caps(&cap_runs(&moving.shortcut.keys, &Query::default()), false))
            .child(faint("→".to_owned()))
            .child(to);

        let title = fill(&m.move_title, &[("name", &moving.shortcut.name)]);
        pane_shell(
            title,
            keys,
            self.move_sections(),
            Self::free_choices(&moving.free, m, cx),
            m,
        )
        .into_any_element()
    }

    /// The free keys to click, one line per modifier set.
    fn free_choices(free: &[Keys], m: &Messages, cx: &mut Context<Self>) -> Option<AnyElement> {
        if free.is_empty() {
            return None;
        }
        let d = design();
        let colors = &d.colors;
        let mods_of = |keys: &Keys| keys.chords()[0].mods;
        let rows: Vec<AnyElement> = free
            .chunk_by(|a, b| mods_of(a) == mods_of(b))
            .map(|set| {
                let mods = mods_of(&set[0])
                    .names()
                    .into_iter()
                    .map(|name| (cap_label(name), false));
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap(pt(d.spacing.list.gap))
                    .child(caps(&[mods.collect()], false))
                    .children(set.iter().map(|keys| {
                        let chosen = keys.clone();
                        div()
                            .id(SharedString::from(format!("free-{keys}")))
                            .test_support()
                            .cursor_pointer()
                            .rounded(pt(d.rounded.chip))
                            .hover(|style| style.bg(colors.hover))
                            .child(caps(&[vec![(cap_label(&keys.chords()[0].key), false)]], false))
                            .on_click(cx.listener(move |this, _, _, cx| this.choose_keys(chosen.clone(), cx)))
                    }))
                    .into_any_element()
            })
            .collect();
        Some(
            v_flex()
                .gap(pt(d.spacing.list.gap))
                .child(section_title("check", colors.green, &m.free_keys))
                .children(rows)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(stroke: &'static str) -> Option<String> {
        keys_from(&Keystroke::parse(stroke).unwrap()).map(|keys| keys.to_string())
    }

    #[test]
    fn reads_the_pressed_key_and_not_what_it_types() {
        for (stroke, want) in [
            ("alt-m->µ", "opt+m"),
            ("ctrl-alt-m", "ctrl+opt+m"),
            ("shift-cmd-.", "shift+cmd+."),
            ("cmd-?", "shift+cmd+/"),
            ("cmd-+", "shift+cmd+="),
            ("cmd-backspace", "cmd+delete"),
            ("cmd-delete", "cmd+forwarddelete"),
            ("cmd-enter", "cmd+enter"),
            ("ctrl-space", "ctrl+space"),
            ("alt-left", "opt+left"),
            ("fn-g", "fn+g"),
            ("f5", "f5"),
        ] {
            assert_eq!(read(stroke).as_deref(), Some(want), "{stroke}");
        }
        assert_eq!(read("cmd-insert"), None, "a key no source can name");
    }
}
