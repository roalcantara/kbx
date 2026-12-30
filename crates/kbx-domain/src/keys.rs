//! Keyboard shortcuts: modifiers, chords, sequences and source-specific parsers.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Modifier keys held during a chord, stored as a bitmask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Mods(u8);

impl Mods {
    /// No modifiers.
    pub const NONE: Self = Self(0);
    /// The Fn / Globe key.
    pub const FN: Self = Self(1 << 0);
    /// The Control key.
    pub const CTRL: Self = Self(1 << 1);
    /// The Option / Alt key.
    pub const OPT: Self = Self(1 << 2);
    /// The Shift key.
    pub const SHIFT: Self = Self(1 << 3);
    /// The Command / Super key.
    pub const CMD: Self = Self(1 << 4);

    /// Combines two modifier sets.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether every modifier in `other` is present in `self`.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Whether no modifiers are set.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The present modifiers in canonical cap order: `fn`, `ctrl`, `opt`, `shift`, `cmd`.
    #[must_use]
    pub fn names(self) -> Vec<&'static str> {
        let mut out = Vec::with_capacity(5);
        for (flag, name) in [
            (Self::FN, "fn"),
            (Self::CTRL, "ctrl"),
            (Self::OPT, "opt"),
            (Self::SHIFT, "shift"),
            (Self::CMD, "cmd"),
        ] {
            if self.contains(flag) {
                out.push(name);
            }
        }
        out
    }
}

/// One combination of modifiers and a canonical lowercase key name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Chord {
    /// Modifiers held with `key`.
    pub mods: Mods,
    /// Canonical lowercase key name (e.g. `"a"`, `"left"`, `"space"`, `"f5"`, `"1-0"`).
    pub key: String,
}

impl Chord {
    /// The chord's parts in cap order: `fn`, `ctrl`, `opt`, `shift`, `cmd`, then the key.
    #[must_use]
    pub fn parts(&self) -> Vec<String> {
        let mut out: Vec<String> = self.mods.names().into_iter().map(str::to_string).collect();
        out.push(self.key.clone());
        out
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for name in self.mods.names() {
            f.write_str(name)?;
            f.write_str("+")?;
        }
        f.write_str(&self.key)
    }
}

/// A non-empty sequence of one or more key chords.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Keys(Vec<Chord>);

/// Why a key string could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KeysError {
    /// The input contained no key tokens.
    #[error("empty key string")]
    Empty,
    /// Modifiers were given with no terminating key.
    #[error("modifiers without a key: {0}")]
    ModifiersOnly(String),
    /// A token was not a known modifier or key name.
    #[error("unknown key token: {0}")]
    Unknown(String),
}

impl Keys {
    /// Builds `Keys` from a non-empty list of chords.
    ///
    /// # Errors
    ///
    /// Returns [`KeysError::Empty`] if `chords` is empty.
    pub fn from_chords(chords: Vec<Chord>) -> Result<Self, KeysError> {
        if chords.is_empty() {
            return Err(KeysError::Empty);
        }
        Ok(Self(chords))
    }

    /// Builds a single-chord `Keys` directly from canonical parts.
    #[must_use]
    pub fn single(mods: Mods, key: impl Into<String>) -> Self {
        Self(vec![Chord { mods, key: key.into() }])
    }

    /// Parses Keyclash, `hotkeys.json`, notes, or owner-typed key text.
    ///
    /// # Errors
    ///
    /// Returns [`KeysError`] if the text is empty, ends in bare modifiers, or holds an unknown token.
    pub fn parse(text: &str) -> Result<Self, KeysError> {
        let tokens = tokenize_plain(text);
        if tokens.is_empty() {
            return Err(KeysError::Empty);
        }
        let mut chords = Vec::new();
        let mut mods = Mods::NONE;
        for token in &tokens {
            if let Some(chord) = accumulate_chord(&mut mods, token)? {
                chords.push(chord);
            }
        }
        if !mods.is_empty() {
            return Err(KeysError::ModifiersOnly(text.trim().to_string()));
        }
        Self::from_chords(chords)
    }

    /// Parses a Neovim `lhs` mapping string, preserving uppercase letters as shifted.
    ///
    /// # Errors
    ///
    /// Returns [`KeysError`] if `lhs` is empty or contains a malformed or unknown `<...>` key.
    pub fn parse_vim(lhs: &str) -> Result<Self, KeysError> {
        if lhs.is_empty() {
            return Err(KeysError::Empty);
        }
        let mut chords = Vec::new();
        let mut i = 0;
        while i < lhs.len() {
            let rest = &lhs[i..];
            if let Some(after_lt) = rest.strip_prefix('<') {
                let Some(end) = after_lt.find('>') else {
                    return Err(KeysError::Unknown(rest.to_string()));
                };
                let inside = &after_lt[..end];
                chords.push(parse_vim_angle(inside)?);
                i += end + 2;
            } else if let Some(ch) = rest.chars().next() {
                chords.push(parse_vim_char(ch));
                i += ch.len_utf8();
            }
        }
        Self::from_chords(chords)
    }

    /// Parses a Ghostty `keybind` trigger (e.g. `super+shift+comma`, `ctrl+a>n`).
    ///
    /// # Errors
    ///
    /// Returns [`KeysError`] if the trigger is empty, has bare modifiers, or uses an unknown token.
    pub fn parse_ghostty(trigger: &str) -> Result<Self, KeysError> {
        let trimmed = trigger.trim();
        if trimmed.is_empty() {
            return Err(KeysError::Empty);
        }
        let chord_strs = split_ghostty_sequence(trimmed);
        let mut chords = Vec::with_capacity(chord_strs.len());
        for part in chord_strs {
            let tokens = split_ghostty_chord(part);
            if tokens.is_empty() {
                return Err(KeysError::Empty);
            }
            let mut mods = Mods::NONE;
            let mut chord = None;
            for token in tokens {
                if chord.is_some() {
                    return Err(KeysError::Unknown(token.to_string()));
                }
                chord = accumulate_chord(&mut mods, token)?;
            }
            let Some(done) = chord else {
                return Err(KeysError::ModifiersOnly(part.to_string()));
            };
            chords.push(done);
        }
        Self::from_chords(chords)
    }

    /// The chords in sequence order.
    #[must_use]
    pub fn chords(&self) -> &[Chord] {
        &self.0
    }

    /// Expands a `"1-0"` range chord into its ten individual digit combinations; returns `self` otherwise.
    #[must_use]
    pub fn expand(&self) -> Vec<Self> {
        if let [only] = self.0.as_slice()
            && only.key == "1-0"
        {
            return ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0']
                .into_iter()
                .map(|digit| Self::single(only.mods, digit.to_string()))
                .collect();
        }
        vec![self.clone()]
    }

    /// Per-chord cap labels in display order (`fn`, `ctrl`, `opt`, `shift`, `cmd`, then the key).
    #[must_use]
    pub fn parts(&self) -> Vec<Vec<String>> {
        self.0.iter().map(Chord::parts).collect()
    }

    /// Human-readable symbol string for display and Markdown export (e.g. `"⌃ ⌥ N"`).
    #[must_use]
    pub fn pretty(&self) -> String {
        self.parts()
            .into_iter()
            .flat_map(|chord| chord.into_iter().map(|part| cap_label(&part)))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Formats one canonical key or modifier part into its macOS cap label.
#[must_use]
pub fn cap_label(part: &str) -> String {
    match part {
        "fn" => "fn".to_string(),
        "ctrl" => "⌃".to_string(),
        "opt" => "⌥".to_string(),
        "shift" => "⇧".to_string(),
        "cmd" => "⌘".to_string(),
        "left" => "←".to_string(),
        "right" => "→".to_string(),
        "up" => "↑".to_string(),
        "down" => "↓".to_string(),
        "enter" => "↵".to_string(),
        "tab" => "⇥".to_string(),
        "delete" => "⌫".to_string(),
        "forwarddelete" => "⌦".to_string(),
        "space" => "␣".to_string(),
        "escape" => "esc".to_string(),
        "1-0" => "1–0".to_string(),
        other if other.len() == 1 => other.to_ascii_uppercase(),
        other if other.starts_with('f') && other[1..].bytes().all(|b| b.is_ascii_digit()) => other.to_ascii_uppercase(),
        other => other.to_string(),
    }
}

impl fmt::Display for Keys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (idx, chord) in self.0.iter().enumerate() {
            if idx > 0 {
                f.write_str(" ")?;
            }
            write!(f, "{chord}")?;
        }
        Ok(())
    }
}

impl Serialize for Keys {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Keys {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

/// Accumulates a modifier into `mods` or completes a [`Chord`] on a key token.
fn accumulate_chord(mods: &mut Mods, token: &str) -> Result<Option<Chord>, KeysError> {
    if let Some(m) = modifier(token) {
        *mods = mods.union(m);
        Ok(None)
    } else {
        let (extra, key) = canonical_key(token)?;
        let chord = Chord {
            mods: mods.union(extra),
            key,
        };
        *mods = Mods::NONE;
        Ok(Some(chord))
    }
}

/// Recognises a modifier word or symbol, returning its [`Mods`] flags.
#[must_use]
pub fn modifier(word: &str) -> Option<Mods> {
    match word {
        "⌘" => return Some(Mods::CMD),
        "⇧" => return Some(Mods::SHIFT),
        "⌥" | "⎇" => return Some(Mods::OPT),
        "⌃" => return Some(Mods::CTRL),
        "✦" => return Some(Mods::CTRL.union(Mods::OPT).union(Mods::CMD)),
        "⏺" | "🌐" => return Some(Mods::FN),
        _ => {}
    }
    match word.to_ascii_lowercase().as_str() {
        "fn" | "function" | "globe" => Some(Mods::FN),
        "ctrl" | "control" | "ctl" => Some(Mods::CTRL),
        "opt" | "option" | "alt" => Some(Mods::OPT),
        "shift" => Some(Mods::SHIFT),
        "cmd" | "command" | "super" | "meta" => Some(Mods::CMD),
        "hyper" => Some(Mods::CTRL.union(Mods::OPT).union(Mods::CMD)),
        _ => None,
    }
}

/// Single-character glyphs that stand alone even when glued to adjacent tokens.
fn is_standalone_glyph(ch: char) -> bool {
    matches!(
        ch,
        '⌘' | '⌥'
            | '⎇'
            | '⌃'
            | '⇧'
            | '✦'
            | '⏺'
            | '🌐'
            | '↵'
            | '⏎'
            | '⇥'
            | '␣'
            | '⎋'
            | '⌫'
            | '⌦'
            | '←'
            | '→'
            | '↑'
            | '↓'
            | '⇱'
            | '⇲'
            | '⇞'
            | '⇟'
            | '−'
    )
}

/// Splits plain key text into raw tokens, treating `+` as a separator when another token follows.
pub(crate) fn tokenize_plain(text: &str) -> Vec<String> {
    let mut raw = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        if ch == '+' {
            chars.next();
            raw.push("+".to_string());
            continue;
        }
        if is_standalone_glyph(ch) {
            chars.next();
            raw.push(ch.to_string());
            continue;
        }
        let mut word = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_whitespace() || c == '+' || is_standalone_glyph(c) {
                break;
            }
            word.push(c);
            chars.next();
        }
        raw.push(word);
    }

    // Drop `+` tokens that act as separators between two tokens; keep a literal `+` key.
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == "+" && !out.is_empty() && i + 1 < raw.len() {
            i += 1;
            continue;
        }
        out.push(raw[i].clone());
        i += 1;
    }
    out
}

/// The character `key` types with ⇧ on a US keyboard, when it is not a letter (`.` → `>`).
#[must_use]
pub fn with_shift(key: &str) -> Option<char> {
    "?!@#$%^&*()_+{}|:\"<>~"
        .chars()
        .find(|ch| shifted_symbol(*ch) == Some(key))
}

/// Maps a US shifted punctuation character to its unshifted base key.
fn shifted_symbol(ch: char) -> Option<&'static str> {
    Some(match ch {
        '?' => "/",
        '!' => "1",
        '@' => "2",
        '#' => "3",
        '$' => "4",
        '%' => "5",
        '^' => "6",
        '&' => "7",
        '*' => "8",
        '(' => "9",
        ')' => "0",
        '_' => "-",
        '+' => "=",
        '{' => "[",
        '}' => "]",
        '|' => "\\",
        ':' => ";",
        '"' => "'",
        '<' => ",",
        '>' => ".",
        '~' => "`",
        _ => return None,
    })
}

/// Normalises a key token (non-modifier) into `(extra_mods, canonical_key)`.
pub(crate) fn canonical_key(token: &str) -> Result<(Mods, String), KeysError> {
    let lower = token.to_ascii_lowercase();
    let named = match lower.as_str() {
        "enter" | "return" | "return_or_enter" | "cr" | "↵" | "⏎" => Some((Mods::NONE, "enter")),
        "tab" | "⇥" => Some((Mods::NONE, "tab")),
        "space" | "␣" => Some((Mods::NONE, "space")),
        "escape" | "esc" | "⎋" => Some((Mods::NONE, "escape")),
        "delete" | "backspace" | "bs" | "delete_or_backspace" | "⌫" => Some((Mods::NONE, "delete")),
        "forwarddelete" | "forward_delete" | "del" | "⌦" => Some((Mods::NONE, "forwarddelete")),
        "left" | "arrow_left" | "←" => Some((Mods::NONE, "left")),
        "right" | "arrow_right" | "→" => Some((Mods::NONE, "right")),
        "up" | "arrow_up" | "↑" => Some((Mods::NONE, "up")),
        "down" | "arrow_down" | "↓" => Some((Mods::NONE, "down")),
        "home" | "⇱" => Some((Mods::NONE, "home")),
        "end" | "⇲" => Some((Mods::NONE, "end")),
        "pageup" | "page_up" | "⇞" => Some((Mods::NONE, "pageup")),
        "pagedown" | "page_down" | "⇟" => Some((Mods::NONE, "pagedown")),
        "1-0" | "1–0" | "1…0" => Some((Mods::NONE, "1-0")),
        "bracket_left" => Some((Mods::NONE, "[")),
        "bracket_right" => Some((Mods::NONE, "]")),
        "comma" => Some((Mods::NONE, ",")),
        "period" => Some((Mods::NONE, ".")),
        "slash" => Some((Mods::NONE, "/")),
        "backslash" | "bslash" => Some((Mods::NONE, "\\")),
        "semicolon" => Some((Mods::NONE, ";")),
        "quote" => Some((Mods::NONE, "'")),
        "backquote" => Some((Mods::NONE, "`")),
        "minus" | "−" => Some((Mods::NONE, "-")),
        "equal" => Some((Mods::NONE, "=")),
        "plus" => Some((Mods::SHIFT, "=")),
        "lt" => Some((Mods::SHIFT, ",")),
        "bar" => Some((Mods::SHIFT, "\\")),
        _ => None,
    };
    if let Some((mods, key)) = named {
        return Ok((mods, key.to_string()));
    }

    if let Some(digit) = lower.strip_prefix("digit_")
        && digit.len() == 1
        && digit.bytes().all(|b| b.is_ascii_digit())
    {
        return Ok((Mods::NONE, digit.to_string()));
    }

    if let Some(num) = lower.strip_prefix('f')
        && let Ok(n) = num.parse::<u8>()
        && (1..=20).contains(&n)
    {
        return Ok((Mods::NONE, lower));
    }

    let mut chars = token.chars();
    if let (Some(ch), None) = (chars.next(), chars.next()) {
        if let Some(base) = shifted_symbol(ch) {
            return Ok((Mods::SHIFT, base.to_string()));
        }
        return Ok((Mods::NONE, ch.to_lowercase().to_string()));
    }

    Err(KeysError::Unknown(token.to_string()))
}

/// Parses a single literal character in a Neovim `lhs` mapping.
fn parse_vim_char(ch: char) -> Chord {
    if ch == ' ' {
        return Chord {
            mods: Mods::NONE,
            key: "space".to_string(),
        };
    }
    if ch.is_ascii_uppercase() {
        return Chord {
            mods: Mods::SHIFT,
            key: ch.to_ascii_lowercase().to_string(),
        };
    }
    if let Some(base) = shifted_symbol(ch) {
        return Chord {
            mods: Mods::SHIFT,
            key: base.to_string(),
        };
    }
    Chord {
        mods: Mods::NONE,
        key: ch.to_lowercase().to_string(),
    }
}

/// Parses the contents of a Neovim `<...>` notation (without the angle brackets).
fn parse_vim_angle(inside: &str) -> Result<Chord, KeysError> {
    if inside.is_empty() {
        return Err(KeysError::Unknown("<>".to_string()));
    }
    let mut mods = Mods::NONE;
    let mut rest = inside;
    while rest.len() >= 2 && rest.as_bytes().get(1) == Some(&b'-') {
        let prefix = match rest.as_bytes()[0].to_ascii_lowercase() {
            b'c' => Some(Mods::CTRL),
            b'm' | b'a' => Some(Mods::OPT),
            b's' => Some(Mods::SHIFT),
            b'd' => Some(Mods::CMD),
            _ => None,
        };
        let Some(m) = prefix else {
            break;
        };
        mods = mods.union(m);
        rest = &rest[2..];
        if rest.is_empty() {
            return Err(KeysError::ModifiersOnly(format!("<{inside}>")));
        }
    }
    let (extra, key) = canonical_key(rest)?;
    Ok(Chord {
        mods: mods.union(extra),
        key,
    })
}

/// Splits a Ghostty trigger into sequence chords separated by `>`, keeping literal `>` after `+`.
fn split_ghostty_sequence(trigger: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = trigger.as_bytes();
    let mut start = 0;
    for (idx, &b) in bytes.iter().enumerate() {
        if b == b'>' && idx > start && bytes[idx - 1] != b'+' {
            out.push(&trigger[start..idx]);
            start = idx + 1;
        }
    }
    out.push(&trigger[start..]);
    out
}

/// Splits a single Ghostty chord on `+`, preserving a trailing literal `+` (e.g. `super++`).
fn split_ghostty_chord(chord: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = chord.as_bytes();
    let mut start = 0;
    let mut idx = 0;
    while idx < bytes.len() {
        if bytes[idx] == b'+' && idx > start && idx + 1 < bytes.len() {
            out.push(&chord[start..idx]);
            start = idx + 1;
        }
        idx += 1;
    }
    if start < chord.len() {
        out.push(&chord[start..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_spelling_as_the_same_keys() {
        for (text, want) in [
            ("shift cmd k", "shift+cmd+k"),
            ("⌘⇧K", "shift+cmd+k"),
            ("Command + Shift + k", "shift+cmd+k"),
            ("✦ g", "ctrl+opt+cmd+g"),
            ("⏺⇧W", "fn+shift+w"),
            ("fn g", "fn+g"),
            ("⌃X ⌃E", "ctrl+x ctrl+e"),
            ("space s d", "space s d"),
            ("return_or_enter", "enter"),
            ("cmd delete_or_backspace", "cmd+delete"),
            ("⌘?", "shift+cmd+/"),
            ("cmd plus", "shift+cmd+="),
        ] {
            assert_eq!(Keys::parse(text).unwrap().to_string(), want, "{text}");
        }
    }

    #[test]
    fn neovim_tells_d_from_shift_d() {
        for (lhs, want) in [
            ("d", "d"),
            ("D", "shift+d"),
            ("<C-D>", "ctrl+d"),
            ("<C-d>", "ctrl+d"),
            (" sd", "space s d"),
            ("<M-j>", "opt+j"),
            ("<S-Tab>", "shift+tab"),
            ("<CR>", "enter"),
            ("gd", "g d"),
            ("<lt>", "shift+,"),
            ("?", "shift+/"),
        ] {
            assert_eq!(Keys::parse_vim(lhs).unwrap().to_string(), want, "{lhs}");
        }
    }

    #[test]
    fn reads_ghostty_triggers() {
        for (t, want) in [
            ("super+shift+comma", "shift+cmd+,"),
            ("super+=", "cmd+="),
            ("ctrl+alt+arrow_left", "ctrl+opt+left"),
            ("super+digit_8", "cmd+8"),
            ("super+bracket_left", "cmd+["),
            ("ctrl+a>n", "ctrl+a n"),
        ] {
            assert_eq!(Keys::parse_ghostty(t).unwrap().to_string(), want, "{t}");
        }
    }

    #[test]
    fn a_range_stands_for_ten_keys() {
        let all = Keys::parse("fn 1-0").unwrap().expand();
        assert_eq!(all.len(), 10);
        assert_eq!(all[0].to_string(), "fn+1");
        assert_eq!(all[9].to_string(), "fn+0");
    }

    #[test]
    fn refuses_text_without_a_key() {
        assert_eq!(Keys::parse("  "), Err(KeysError::Empty));
        assert!(matches!(Keys::parse("cmd"), Err(KeysError::ModifiersOnly(_))));
        assert!(matches!(Keys::parse("double cmd"), Err(KeysError::Unknown(_))));
        assert_eq!(Keys::parse_vim(""), Err(KeysError::Empty));
        assert!(matches!(Keys::parse_vim("<C->"), Err(KeysError::ModifiersOnly(_))));
        assert!(matches!(Keys::parse_vim("<unclosed"), Err(KeysError::Unknown(_))));
        assert_eq!(Keys::parse_ghostty(""), Err(KeysError::Empty));
        assert!(matches!(Keys::parse_ghostty("super"), Err(KeysError::ModifiersOnly(_))));
    }

    #[test]
    fn survives_json() {
        let keys = Keys::parse("⌃X ⌃E").unwrap();
        let json = serde_json::to_string(&keys).unwrap();
        assert_eq!(json, "\"ctrl+x ctrl+e\"");
        let back: Keys = serde_json::from_str(&json).unwrap();
        assert_eq!(back, keys);
    }

    #[test]
    fn round_trips_parts_modifiers_and_fixture_keys() {
        assert_eq!(modifier("alt"), Some(Mods::OPT));
        assert_eq!(modifier("⌘"), Some(Mods::CMD));
        assert_eq!(modifier("hyper"), Some(Mods::CTRL.union(Mods::OPT).union(Mods::CMD)));
        assert_eq!(modifier("✦"), modifier("hyper"));
        assert_eq!(modifier("⏺"), Some(Mods::FN));
        assert_eq!(modifier("🌐"), Some(Mods::FN));
        assert_eq!(modifier("unknown"), None);

        let keys = Keys::parse("cmd+shift+fn+k").unwrap();
        assert_eq!(keys.parts(), vec![vec!["fn", "shift", "cmd", "k"]]);
        assert_eq!(Keys::parse(&keys.to_string()).unwrap(), keys);

        // Every valid key in the Task 1 fixtures round-trips through Display -> Keys::parse.
        let kc: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/shortcuts/keyclash.json")).unwrap();
        for row in kc["all_shortcuts"].as_array().unwrap() {
            let typed = row["typed"].as_str().unwrap();
            if typed == "double cmd" {
                continue;
            }
            let parsed = Keys::parse(typed).unwrap_or_else(|e| panic!("keyclash {typed}: {e}"));
            assert_eq!(Keys::parse(&parsed.to_string()).unwrap(), parsed);
        }
        let hk: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/shortcuts/hotkeys.json")).unwrap();
        for row in hk.as_array().unwrap() {
            let raw = row["keys"].as_str().unwrap();
            let parsed = Keys::parse(raw).unwrap_or_else(|e| panic!("hotkeys {raw}: {e}"));
            assert_eq!(Keys::parse(&parsed.to_string()).unwrap(), parsed);
        }
        for line in include_str!("../tests/fixtures/shortcuts/ghostty.txt").lines() {
            let Some(rest) = line.strip_prefix("keybind = ") else {
                continue;
            };
            let split_at = rest
                .match_indices('=')
                .find(|&(idx, _)| idx == 0 || rest.as_bytes()[idx - 1] != b'+')
                .unwrap()
                .0;
            let trigger = &rest[..split_at];
            if matches!(trigger, "copy" | "paste") {
                continue;
            }
            let parsed = Keys::parse_ghostty(trigger).unwrap_or_else(|e| panic!("ghostty {trigger}: {e}"));
            assert_eq!(Keys::parse(&parsed.to_string()).unwrap(), parsed);
        }
        let nv: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/shortcuts/neovim.json")).unwrap();
        for row in nv.as_array().unwrap() {
            let lhs = row["lhs"].as_str().unwrap();
            let parsed = Keys::parse_vim(lhs).unwrap_or_else(|e| panic!("neovim {lhs}: {e}"));
            assert_eq!(Keys::parse(&parsed.to_string()).unwrap(), parsed);
        }
    }
}
