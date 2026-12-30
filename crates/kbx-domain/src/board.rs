//! The shortcuts board: planned moves applied, clashes judged, and indexed for fast lookup.

use std::collections::{BTreeSet, HashMap};

use crate::contexts::{Contexts, Layer};
use crate::keys::{Chord, Keys};
use crate::plan::Plan;
use crate::shortcut::Shortcut;

/// The four shortcut statuses shown as icons, filter choices, and app-heading totals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Status {
    /// Shares its keys with a shortcut active at the same time, right now.
    ClashesHere,
    /// Shares its keys with a shortcut active together only while another app is in front.
    ClashesElsewhere,
    /// Depends on focus or conditions kbx cannot see.
    MayClash,
    /// Has a planned move in `plan.json`.
    Planned,
}

impl Status {
    /// All four statuses in display order.
    pub const ALL: [Self; 4] = [Self::ClashesHere, Self::ClashesElsewhere, Self::MayClash, Self::Planned];
}

/// How two shortcuts sharing keys relate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Same action name or a standard macOS pair (Cmd+M, Shift+Cmd+/, Cmd+Backquote).
    SameResult,
    /// Belong to contexts that are never active at the same time.
    NeverTogether,
    /// Same unconfigured app (typically menu variants); no clash mark.
    Variant,
    /// An active or potential clash.
    Clash(Status),
}

/// Another shortcut that uses overlapping keys with this entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Use {
    /// Index into [`Board::entries`].
    pub other: usize,
    /// Relationship verdict.
    pub verdict: Verdict,
    /// Whether `other` receives the keys before this entry.
    pub other_first: bool,
}

/// A shortcut paired with its optional planned keys and all overlapping uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    /// The underlying shortcut.
    pub shortcut: Shortcut,
    /// Planned replacement keys, if a move exists in [`Plan`].
    pub planned: Option<Keys>,
    /// Overlapping shortcuts across the board.
    pub uses: Vec<Use>,
    /// Pre-lowercased searchable text (`name`, `app`, `group`, `detail`) cached on the board.
    pub(crate) haystack: String,
}

impl Judged {
    /// Effective keys: the planned keys when moved, otherwise the original keys.
    #[must_use]
    pub fn keys(&self) -> &Keys {
        self.planned.as_ref().unwrap_or(&self.shortcut.keys)
    }

    /// Whether this shortcut carries `status`.
    #[must_use]
    pub fn has(&self, status: Status) -> bool {
        match status {
            Status::Planned => self.planned.is_some(),
            _ => self.uses.iter().any(|u| u.verdict == Verdict::Clash(status)),
        }
    }
}

/// All shortcuts with planned moves applied and clashes judged for a given front app.
#[derive(Debug, Clone)]
pub struct Board {
    entries: Vec<Judged>,
    contexts: Contexts,
    front: Option<String>,
    /// Maps the first chord of each expanded effective key to indices in `entries`.
    pub(crate) by_first: HashMap<Chord, Vec<usize>>,
    /// Cached expanded effective keys per entry (avoids re-expanding during judging and free lookup).
    pub(crate) expanded: Vec<Vec<Keys>>,
}

impl Board {
    /// Builds a board, applying `plan` and judging every clash for `front`.
    #[must_use]
    pub fn new(shortcuts: Vec<Shortcut>, contexts: Contexts, plan: &Plan, front: Option<&str>) -> Self {
        let mut entries: Vec<Judged> = Vec::with_capacity(shortcuts.len());
        let mut expanded: Vec<Vec<Keys>> = Vec::with_capacity(shortcuts.len());
        let mut by_first: HashMap<Chord, Vec<usize>> = HashMap::new();

        for (idx, shortcut) in shortcuts.into_iter().enumerate() {
            let planned = plan.target(&shortcut).cloned();
            let effective = planned.as_ref().unwrap_or(&shortcut.keys);
            let exp = effective.expand();
            for ek in &exp {
                if let Some(first) = ek.chords().first() {
                    let bucket = by_first.entry(first.clone()).or_default();
                    if bucket.last().copied() != Some(idx) {
                        bucket.push(idx);
                    }
                }
            }
            let haystack = build_haystack(&shortcut);
            expanded.push(exp);
            entries.push(Judged {
                shortcut,
                planned,
                uses: Vec::new(),
                haystack,
            });
        }

        let mut board = Self {
            entries,
            contexts,
            front: front.map(str::to_string),
            by_first,
            expanded,
        };

        for idx in 0..board.entries.len() {
            let uses = board.compute_uses(idx, &board.expanded[idx].clone());
            board.entries[idx].uses = uses;
        }

        board
    }

    /// All judged shortcuts in board order.
    #[must_use]
    pub fn entries(&self) -> &[Judged] {
        &self.entries
    }

    /// The front app the board was judged for, if known.
    #[must_use]
    pub fn front(&self) -> Option<&str> {
        self.front.as_deref()
    }

    /// The context rules used to judge this board.
    #[must_use]
    pub fn contexts(&self) -> &Contexts {
        &self.contexts
    }

    /// Computes what `entries[moving]` would overlap with if it had `keys`.
    #[must_use]
    pub fn uses_of(&self, moving: usize, keys: &Keys) -> Vec<Use> {
        self.compute_uses(moving, &keys.expand())
    }

    /// Returns the precedence rank of `shortcut`: smaller gets the keys first.
    pub(crate) fn rank(&self, shortcut: &Shortcut) -> (u8, usize) {
        match self.contexts.layer(shortcut) {
            Layer::Everywhere => (0, self.contexts.everywhere_rank(&shortcut.app)),
            Layer::App => (1, 0),
            Layer::Inside => (2, 0),
        }
    }

    fn compute_uses(&self, me: usize, my_expanded: &[Keys]) -> Vec<Use> {
        let mut candidates = BTreeSet::new();
        for ek in my_expanded {
            if let Some(first) = ek.chords().first()
                && let Some(bucket) = self.by_first.get(first)
            {
                for &other in bucket {
                    if other != me {
                        candidates.insert(other);
                    }
                }
            }
        }

        let me_sc = &self.entries[me].shortcut;
        let my_rank = self.rank(me_sc);
        let mut uses = Vec::new();

        for other in candidates {
            let other_sc = &self.entries[other].shortcut;
            let other_rank = self.rank(other_sc);
            let Some(collision) = find_collision(my_expanded, my_rank, &self.expanded[other], other_rank) else {
                continue;
            };
            let verdict = self.judge_pair(me_sc, other_sc, collision);
            uses.push(Use {
                other,
                verdict,
                other_first: other_rank < my_rank,
            });
        }
        uses
    }

    fn judge_pair(&self, a: &Shortcut, b: &Shortcut, collision: Collision<'_>) -> Verdict {
        // Rule 1: same name or standard macOS pair.
        let exact_same_result = matches!(
            collision,
            Collision::Exact(k) if self.contexts.same_result.iter().any(|sr| sr == k)
        );
        if a.name.eq_ignore_ascii_case(&b.name) || exact_same_result {
            return Verdict::SameResult;
        }

        // Rule 2: never active together.
        if !self.contexts.together(a, b) {
            return Verdict::NeverTogether;
        }

        // Rule 3: same app.
        if a.app == b.app {
            return if self.contexts.is_configured(&a.app) {
                Verdict::Clash(Status::MayClash)
            } else {
                Verdict::Variant
            };
        }

        // Rules 4, 5, 6: different apps that can be active together.
        let la = self.contexts.layer(a);
        let lb = self.contexts.layer(b);
        let front = self.front.as_deref();

        let (active_now, host_with_inside) = match (la, lb) {
            (Layer::Everywhere, Layer::Everywhere) => (true, None),
            (Layer::Everywhere, Layer::App) => (front == Some(b.app.as_str()), None),
            (Layer::App, Layer::Everywhere) => (front == Some(a.app.as_str()), None),
            (Layer::Everywhere, Layer::Inside) | (Layer::Inside, Layer::Everywhere) => {
                (front.is_some_and(|f| self.contexts.is_host(f)), None)
            }
            (Layer::App, Layer::Inside) => (front == Some(a.app.as_str()), Some(a.app.as_str())),
            (Layer::Inside, Layer::App) => (front == Some(b.app.as_str()), Some(b.app.as_str())),
            (Layer::App, Layer::App) | (Layer::Inside, Layer::Inside) => (false, None),
        };

        // Rule 4: the place where both are active is not in front.
        if !active_now {
            return Verdict::Clash(Status::ClashesElsewhere);
        }

        // Rule 5: unclear host (e.g. VS Code) gets keys before an Inside context.
        if let Some(host) = host_with_inside
            && self.contexts.is_unclear(host)
        {
            return Verdict::Clash(Status::MayClash);
        }

        // Rule 6: active together right now.
        Verdict::Clash(Status::ClashesHere)
    }
}

/// Builds the pre-lowercased searchable text for a shortcut.
fn build_haystack(s: &Shortcut) -> String {
    let mut text = String::with_capacity(s.name.len() + s.app.len() + 32);
    text.push_str(&s.name);
    text.push(' ');
    text.push_str(&s.app);
    if let Some(group) = &s.group {
        text.push(' ');
        text.push_str(group);
    }
    if let Some(detail) = &s.detail {
        text.push(' ');
        text.push_str(detail);
    }
    text.to_lowercase()
}

/// How two expanded key sets collide.
#[derive(Clone, Copy)]
enum Collision<'a> {
    Exact(&'a Keys),
    Prefix,
}

/// Checks if any expanded keys of `a` collide with any of `b`.
fn find_collision<'a>(
    a_keys: &'a [Keys],
    a_rank: (u8, usize),
    b_keys: &[Keys],
    b_rank: (u8, usize),
) -> Option<Collision<'a>> {
    for ka in a_keys {
        for kb in b_keys {
            if ka == kb {
                return Some(Collision::Exact(ka));
            }
            if ka.chords().len() == 1 && kb.chords().len() > 1 && ka.chords()[0] == kb.chords()[0] && a_rank < b_rank {
                return Some(Collision::Prefix);
            }
            if kb.chords().len() == 1 && ka.chords().len() > 1 && kb.chords()[0] == ka.chords()[0] && b_rank < a_rank {
                return Some(Collision::Prefix);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::contexts::tests::sample_contexts;
    use crate::keys::Keys;
    use crate::plan::Plan;
    use crate::shortcut::test_shortcut as make;

    fn verdict(a: (&str, &str, &str), b: (&str, &str, &str), front: Option<&str>) -> (Verdict, bool) {
        let board = Board::new(
            vec![make(a.0, a.1, a.2), make(b.0, b.1, b.2)],
            sample_contexts(),
            &Plan::default(),
            front,
        );
        let u = board.entries()[0]
            .uses
            .iter()
            .find(|u| u.other == 1)
            .expect("expected a use between a and b");
        (u.verdict, u.other_first)
    }

    type Side = (&'static str, &'static str, &'static str);
    type RuleCase = (Side, Side, Option<&'static str>, Verdict, Option<bool>);

    const RULE_CASES: &[RuleCase] = &[
        (
            ("macOS", "Minimize", "⌘M"),
            ("Finder", "Minimize", "⌘M"),
            Some("Finder"),
            Verdict::SameResult,
            None,
        ),
        (
            ("macOS", "Move focus to next window", "⌘`"),
            ("Finder", "Cycle Through Windows", "⌘`"),
            Some("Finder"),
            Verdict::SameResult,
            None,
        ),
        (
            ("Finder", "New", "⌘N"),
            ("Notes", "New Note", "⌘N"),
            Some("Finder"),
            Verdict::NeverTogether,
            None,
        ),
        (
            ("zsh", "Redo", "⌃R"),
            ("neovim", "Search", "⌃R"),
            Some("Ghostty"),
            Verdict::NeverTogether,
            None,
        ),
        (
            ("zsh", "Search", "⌃R"),
            ("Finder", "Reload", "⌃R"),
            Some("Finder"),
            Verdict::NeverTogether,
            None,
        ),
        (
            ("VS Code", "A", "⌘E"),
            ("VS Code", "B", "⌘E"),
            Some("VS Code"),
            Verdict::Clash(Status::MayClash),
            None,
        ),
        (
            ("Finder", "A", "⌘E"),
            ("Finder", "B", "⌘E"),
            Some("Finder"),
            Verdict::Variant,
            None,
        ),
        (
            ("fn layer", "A", "fn F"),
            ("Notes", "B", "fn F"),
            Some("Finder"),
            Verdict::Clash(Status::ClashesElsewhere),
            None,
        ),
        (
            ("Ghostty", "A", "⌃L"),
            ("zsh", "B", "⌃L"),
            Some("Finder"),
            Verdict::Clash(Status::ClashesElsewhere),
            None,
        ),
        (
            ("macOS", "A", "⌘E"),
            ("Finder", "B", "⌘E"),
            None,
            Verdict::Clash(Status::ClashesElsewhere),
            None,
        ),
        (
            ("VS Code", "A", "⌃R"),
            ("zsh", "B", "⌃R"),
            Some("VS Code"),
            Verdict::Clash(Status::MayClash),
            None,
        ),
        (
            ("macOS", "A", "⌘E"),
            ("Finder", "B", "⌘E"),
            Some("Finder"),
            Verdict::Clash(Status::ClashesHere),
            Some(false),
        ),
        (
            ("fn layer", "A", "⌘E"),
            ("macOS", "B", "⌘E"),
            Some("Finder"),
            Verdict::Clash(Status::ClashesHere),
            Some(false),
        ),
        (
            ("fn layer", "A", "⌃L"),
            ("zsh", "B", "⌃L"),
            Some("Ghostty"),
            Verdict::Clash(Status::ClashesHere),
            Some(false),
        ),
        (
            ("Ghostty", "A", "⌃X"),
            ("zsh", "B", "⌃X ⌃E"),
            Some("Ghostty"),
            Verdict::Clash(Status::ClashesHere),
            Some(false),
        ),
    ];

    #[test]
    fn judges_each_rule() {
        for &(a, b, front, want_verdict, want_b_first) in RULE_CASES {
            let (v_fwd, b_first) = verdict(a, b, front);
            let (v_rev, a_first) = verdict(b, a, front);
            assert_eq!(v_fwd, want_verdict, "a={a:?} b={b:?} front={front:?}");
            assert_eq!(v_rev, want_verdict, "reversed b={b:?} a={a:?} front={front:?}");
            if let Some(expected_b_first) = want_b_first {
                assert_eq!(b_first, expected_b_first, "other_first for a={a:?} b={b:?}");
                assert_eq!(a_first, !expected_b_first, "reversed other_first for b={b:?} a={a:?}");
            }
        }
    }

    #[test]
    fn a_move_changes_every_status() {
        let a = make("fn layer", "Fullscreen", "fn f");
        let b = make("Ghostty", "Toggle Full Screen", "fn f");
        let before = Board::new(
            vec![a.clone(), b.clone()],
            sample_contexts(),
            &Plan::default(),
            Some("Ghostty"),
        );
        assert!(before.entries()[0].has(Status::ClashesHere));
        assert!(before.entries()[1].has(Status::ClashesHere));

        let mut plan = Plan::default();
        plan.set(&b, Keys::parse("ctrl opt f").unwrap());
        let after = Board::new(vec![a, b], sample_contexts(), &plan, Some("Ghostty"));
        assert!(!after.entries()[0].has(Status::ClashesHere));
        assert!(!after.entries()[1].has(Status::ClashesHere));
        assert!(after.entries()[1].has(Status::Planned));
        assert_eq!(after.entries()[1].keys().to_string(), "ctrl+opt+f");
    }

    #[test]
    fn a_range_clashes_on_one_digit() {
        let (v, _) = verdict(
            ("fn layer", "Go to space 1–10", "fn 1-0"),
            ("Ghostty", "Tab 3", "fn 3"),
            Some("Ghostty"),
        );
        assert_eq!(v, Verdict::Clash(Status::ClashesHere));
    }

    #[test]
    fn neovim_d_and_shift_d_are_apart() {
        let board = Board::new(
            vec![make("neovim", "Delete", "d"), make("neovim", "Delete EOL", "shift+d")],
            sample_contexts(),
            &Plan::default(),
            Some("Ghostty"),
        );
        assert_eq!(board.entries()[0].uses, []);
        assert_eq!(board.entries()[1].uses, []);
    }

    #[test]
    #[ignore = "release timing check"]
    fn judges_three_thousand_under_50ms() {
        let shortcuts = crate::shortcut::generated_shortcuts(3000);
        let start = Instant::now();
        let board = Board::new(shortcuts, sample_contexts(), &Plan::default(), Some("Ghostty"));
        let elapsed = start.elapsed();
        assert_eq!(board.entries().len(), 3000);
        assert!(
            elapsed.as_millis() < 50,
            "judging 3,000 shortcuts took {} ms (budget 50 ms)",
            elapsed.as_millis()
        );
    }
}
