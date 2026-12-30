//! Search query parsing, matching against judged shortcuts, and keycap highlighting.

use crate::board::Judged;
use crate::keys::{Mods, canonical_key, modifier, tokenize_plain};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Term {
    Mod(Mods),
    Word {
        raw: String,
        canonical: Option<String>,
        single_char: bool,
        single_digit: bool,
    },
}

/// A parsed search query: every term must match (in any order).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Query {
    terms: Vec<Term>,
}

impl Query {
    /// Splits `text` on spaces, `+`, and glued modifier/key symbols into search terms.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut terms = Vec::new();
        for token in tokenize_plain(text) {
            if token == "+" {
                continue;
            }
            if let Some(mods) = modifier(&token) {
                terms.push(Term::Mod(mods));
            } else {
                let raw = token.to_lowercase();
                let canonical = canonical_key(&token).ok().map(|(_, k)| k);
                let single_char = raw.chars().count() == 1;
                let single_digit = raw.len() == 1 && raw.bytes().all(|b| b.is_ascii_digit());
                terms.push(Term::Word {
                    raw,
                    canonical,
                    single_char,
                    single_digit,
                });
            }
        }
        Self { terms }
    }

    /// Whether the query has no terms.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// Returns the combined modifiers when the query is non-empty and consists solely of modifiers.
    #[must_use]
    pub fn only_modifiers(&self) -> Option<Mods> {
        if self.terms.is_empty() {
            return None;
        }
        let mut combined = Mods::NONE;
        for term in &self.terms {
            let Term::Mod(m) = term else {
                return None;
            };
            combined = combined.union(*m);
        }
        Some(combined)
    }

    /// Whether `entry` satisfies every term in the query.
    #[must_use]
    pub fn matches(&self, entry: &Judged) -> bool {
        if self.terms.is_empty() {
            return true;
        }
        let chords = entry.keys().chords();
        let all_mods = chords.iter().fold(Mods::NONE, |acc, c| acc.union(c.mods));

        self.terms.iter().all(|term| match term {
            Term::Mod(m) => all_mods.contains(*m),
            Term::Word {
                raw,
                canonical,
                single_char,
                single_digit,
            } => {
                let key_hit = chords
                    .iter()
                    .any(|c| key_matches(&c.key, raw, canonical.as_deref(), *single_char, *single_digit));
                key_hit || (!*single_char && entry.haystack.contains(raw.as_str()))
            }
        })
    }

    /// Whether one canonical keycap part (from `Keys::parts`) matches any term in the query.
    #[must_use]
    pub fn lights(&self, part: &str) -> bool {
        if let Some(part_mod) = modifier(part) {
            return self.terms.iter().any(|term| match term {
                Term::Mod(m) => m.contains(part_mod),
                Term::Word { .. } => false,
            });
        }
        self.terms.iter().any(|term| match term {
            Term::Mod(_) => false,
            Term::Word {
                raw,
                canonical,
                single_char,
                single_digit,
            } => key_matches(part, raw, canonical.as_deref(), *single_char, *single_digit),
        })
    }
}

fn key_matches(key: &str, raw: &str, canonical: Option<&str>, single_char: bool, single_digit: bool) -> bool {
    if key == raw || canonical.is_some_and(|c| c == key) {
        return true;
    }
    if single_digit && key == "1-0" {
        return true;
    }
    !single_char && key.starts_with(raw)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::board::Board;
    use crate::keys::Keys;
    use crate::plan::Plan;
    use crate::shortcut::{generated_shortcuts, test_shortcut as make};

    fn test_board(shortcuts: Vec<crate::shortcut::Shortcut>, plan: &Plan) -> Board {
        Board::new(
            shortcuts,
            crate::contexts::tests::sample_contexts(),
            plan,
            Some("Ghostty"),
        )
    }

    fn board_from_fixtures() -> Board {
        test_board(crate::merge::tests::fixture_merged(), &Plan::default())
    }

    #[test]
    fn order_and_separator_do_not_matter() {
        let board = board_from_fixtures();
        let want_mods = Some(Mods::SHIFT.union(Mods::CMD));
        let queries = ["cmd+shift", "shift cmd", "⌘⇧", "command SHIFT"];
        let mut results = Vec::new();
        for raw in queries {
            let q = Query::parse(raw);
            assert_eq!(q.only_modifiers(), want_mods, "{raw}");
            assert!(q.lights("cmd"));
            assert!(q.lights("shift"));
            assert!(!q.lights("ctrl"));
            let hits: Vec<usize> = board
                .entries()
                .iter()
                .enumerate()
                .filter(|(_, e)| q.matches(e))
                .map(|(i, _)| i)
                .collect();
            assert!(!hits.is_empty(), "{raw} should match fixtures");
            results.push(hits);
        }
        for hits in &results[1..] {
            assert_eq!(hits, &results[0]);
        }
    }

    #[test]
    fn one_character_is_a_key() {
        let board = test_board(
            vec![
                make("Ghostty", "New Window", "cmd n"),
                make("Ghostty", "Rename Tab", "cmd r"),
            ],
            &Plan::default(),
        );
        let q = Query::parse("n");
        assert!(q.matches(&board.entries()[0]));
        assert!(!q.matches(&board.entries()[1]));
        assert!(q.lights("n"));
    }

    #[test]
    fn a_word_matches_key_name_app_or_group() {
        let board = board_from_fixtures();
        for word in ["left", "split", "ghostty", "spaces"] {
            let q = Query::parse(word);
            assert!(
                board.entries().iter().any(|e| q.matches(e)),
                "expected at least one match for {word}"
            );
        }
        assert!(Query::parse("left").lights("left"));
    }

    #[test]
    fn modifier_words_match_only_keys() {
        let board = test_board(vec![make("Ghostty", "Shift Focus", "cmd j")], &Plan::default());
        let q = Query::parse("shift");
        assert!(!q.matches(&board.entries()[0]));
    }

    #[test]
    fn a_digit_matches_a_range() {
        let board = test_board(vec![make("fn layer", "Go to space 1–10", "fn 1-0")], &Plan::default());
        let q = Query::parse("3");
        assert!(q.matches(&board.entries()[0]));
        assert!(q.lights("1-0"));
    }

    #[test]
    fn planned_keys_are_searched() {
        let sc = make("Ghostty", "Toggle Full Screen", "fn f");
        let mut plan = Plan::default();
        plan.set(&sc, Keys::parse("ctrl opt z").unwrap());
        let board = test_board(vec![sc], &plan);
        assert!(Query::parse("ctrl opt z").matches(&board.entries()[0]));
        assert!(!Query::parse("fn f").matches(&board.entries()[0]));
    }

    #[test]
    fn every_word_must_match() {
        let board = board_from_fixtures();
        let q = Query::parse("ghostty split left");
        let hits: Vec<_> = board
            .entries()
            .iter()
            .filter(|e| q.matches(e))
            .map(|e| e.shortcut.name.as_str())
            .collect();
        assert_eq!(hits, ["Goto split: left"]);
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "timed in release only")]
    fn finds_in_3000_within_a_frame() {
        let board = test_board(generated_shortcuts(3000), &Plan::default());
        let q = Query::parse("shift cmd split");
        let start = Instant::now();
        let count = board.entries().iter().filter(|e| q.matches(e)).count();
        let elapsed = start.elapsed();
        println!("find in 3,000 shortcuts: {} us ({count} hits)", elapsed.as_micros());
        assert!(count > 0);
        assert!(
            elapsed.as_millis() < 16,
            "filtering 3,000 shortcuts took {} ms (budget 16 ms)",
            elapsed.as_millis()
        );
    }
}
