//! Finding free key combinations for an app and modifier set.

use crate::board::Board;
use crate::keys::{Keys, Mods};
use crate::shortcut::{Shortcut, Source};

/// Candidate keys in keyboard order: letters, digits, then punctuation.
const CANDIDATES: &[char] = &[
    'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'v', 'w',
    'x', 'y', 'z', '1', '2', '3', '4', '5', '6', '7', '8', '9', '0', '-', '=', '[', ']', ';', '\'', ',', '.', '/', '`',
    '\\',
];

impl Board {
    /// Whether `keys` has no active use in any context that can be active together with `app`.
    #[must_use]
    pub fn is_free(&self, app: &str, keys: &Keys) -> bool {
        let probe = Shortcut {
            app: app.to_string(),
            bundle: None,
            group: None,
            name: String::new(),
            detail: None,
            id: None,
            keys: keys.clone(),
            system_wide: self.contexts().is_everywhere(app),
            unread_default: false,
            defined_in: None,
            file: None,
            change: None,
            source: Source::Keyclash,
        };

        for ek in keys.expand() {
            let Some(first) = ek.chords().first() else {
                continue;
            };
            let Some(bucket) = self.by_first.get(first) else {
                continue;
            };
            for &idx in bucket {
                let entry = &self.entries()[idx];
                if !self.contexts().together(&probe, &entry.shortcut) {
                    continue;
                }
                for other_ek in &self.expanded[idx] {
                    if ek == *other_ek
                        || (ek.chords().len() == 1
                            && other_ek.chords().len() > 1
                            && ek.chords()[0] == other_ek.chords()[0])
                        || (other_ek.chords().len() == 1
                            && ek.chords().len() > 1
                            && other_ek.chords()[0] == ek.chords()[0])
                    {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// All free single-key combinations with `mods` in `app`, in candidate order.
    #[must_use]
    pub fn free(&self, app: &str, mods: Mods) -> Vec<Keys> {
        CANDIDATES
            .iter()
            .map(|ch| Keys::single(mods, ch.to_string()))
            .filter(|candidate| self.is_free(app, candidate))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::board::Board;
    use crate::contexts::tests::sample_contexts;
    use crate::keys::{Keys, Mods};
    use crate::merge::tests::fixture_merged;
    use crate::plan::Plan;
    use crate::shortcut::test_shortcut as make;

    #[test]
    fn free_leaves_out_what_can_be_active() {
        let board = Board::new(
            vec![make("zsh", "Reverse search", "ctrl r")],
            sample_contexts(),
            &Plan::default(),
            Some("Ghostty"),
        );
        let ctrl_r = Keys::parse("ctrl r").unwrap();
        assert!(!board.is_free("Ghostty", &ctrl_r));
        assert!(board.is_free("Finder", &ctrl_r));
        assert!(!board.free("Ghostty", Mods::CTRL).contains(&ctrl_r));
        assert!(board.free("Finder", Mods::CTRL).contains(&ctrl_r));
    }

    #[test]
    fn the_first_key_of_a_sequence_is_not_free() {
        let board = Board::new(
            vec![make("zsh", "Edit command line", "ctrl x ctrl e")],
            sample_contexts(),
            &Plan::default(),
            Some("Ghostty"),
        );
        let ctrl_x = Keys::parse("ctrl x").unwrap();
        assert!(!board.is_free("Ghostty", &ctrl_x));
        assert!(!board.is_free("zsh", &ctrl_x));
        assert!(board.is_free("Finder", &ctrl_x));
    }

    #[test]
    fn free_uses_the_plan() {
        let sc = make("Ghostty", "New Window", "ctrl opt n");
        let mut plan = Plan::default();
        plan.set(&sc, Keys::parse("ctrl opt m").unwrap());
        let board = Board::new(vec![sc], sample_contexts(), &plan, Some("Ghostty"));
        assert!(board.is_free("Ghostty", &Keys::parse("ctrl opt n").unwrap()));
        assert!(!board.is_free("Ghostty", &Keys::parse("ctrl opt m").unwrap()));
    }

    #[test]
    fn an_everywhere_app_checks_every_app() {
        let board = Board::new(
            vec![make("Notes", "New Note", "cmd n")],
            sample_contexts(),
            &Plan::default(),
            Some("Ghostty"),
        );
        assert!(!board.is_free("fn layer", &Keys::parse("cmd n").unwrap()));
        assert!(board.is_free("fn layer", &Keys::parse("cmd z").unwrap()));
    }

    #[test]
    fn every_free_key_on_fixtures_has_no_active_use() {
        let shortcuts = fixture_merged();
        let apps: BTreeSet<String> = shortcuts.iter().map(|s| s.app.clone()).collect();
        let board = Board::new(shortcuts, sample_contexts(), &Plan::default(), Some("Ghostty"));
        for app in &apps {
            for mods in [Mods::CMD, Mods::CTRL, Mods::FN, Mods::SHIFT.union(Mods::CMD)] {
                let probe = make(app, "Probe", "cmd a");
                for candidate in board.free(app, mods) {
                    for entry in board.entries() {
                        if !board.contexts().together(&probe, &entry.shortcut) {
                            continue;
                        }
                        for ek in entry.keys().expand() {
                            assert_ne!(
                                ek.chords()[0],
                                candidate.chords()[0],
                                "{candidate} was called free in {app}, but collides with {}: {}",
                                entry.shortcut.app,
                                entry.shortcut.name
                            );
                        }
                    }
                }
            }
        }
    }
}
