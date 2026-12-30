//! Ghostty `ghostty +list-keybinds` reader.

use crate::keys::Keys;
use crate::read::Read;
use crate::shortcut::{Shortcut, Source};

/// Parses lines from `ghostty +list-keybinds` into shortcuts.
#[must_use]
pub fn read(text: &str) -> Read {
    let mut out = Read::default();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let body = strip_keybind_prefix(line);
        let Some((raw_trigger, action)) = split_trigger_action(body) else {
            out.skipped += 1;
            continue;
        };
        let (trigger, system_wide) = strip_trigger_flags(raw_trigger);
        if matches!(trigger, "copy" | "paste") {
            continue;
        }
        let Ok(keys) = Keys::parse_ghostty(trigger) else {
            out.skipped += 1;
            continue;
        };
        out.shortcuts.push(Shortcut {
            app: "Ghostty".to_string(),
            bundle: None,
            group: None,
            name: humanize_action(action),
            detail: None,
            id: None,
            keys,
            system_wide,
            unread_default: false,
            defined_in: Some("ghostty +list-keybinds".to_string()),
            file: None,
            change: None,
            source: Source::Ghostty,
        });
    }
    out
}

/// Removes an optional leading `keybind = ` prefix.
fn strip_keybind_prefix(line: &str) -> &str {
    if let Some(rest) = line.strip_prefix("keybind") {
        let trimmed = rest.trim_start();
        if let Some(after_eq) = trimmed.strip_prefix('=') {
            return after_eq.trim_start();
        }
    }
    line
}

/// Splits `trigger=action` at the first `=` not immediately preceded by `+`.
fn split_trigger_action(body: &str) -> Option<(&str, &str)> {
    let bytes = body.as_bytes();
    let idx = body.match_indices('=').find(|&(i, _)| i > 0 && bytes[i - 1] != b'+')?.0;
    let trigger = body[..idx].trim();
    let action = body[idx + 1..].trim();
    if trigger.is_empty() || action.is_empty() {
        return None;
    }
    Some((trigger, action))
}

/// Strips Ghostty trigger prefixes (`global:`, `unconsumed:`, `all:`, `performable:`).
fn strip_trigger_flags(mut trigger: &str) -> (&str, bool) {
    let mut global = false;
    loop {
        if let Some(rest) = trigger.strip_prefix("global:") {
            global = true;
            trigger = rest;
        } else if let Some(rest) = trigger
            .strip_prefix("unconsumed:")
            .or_else(|| trigger.strip_prefix("all:"))
            .or_else(|| trigger.strip_prefix("performable:"))
        {
            trigger = rest;
        } else {
            break;
        }
    }
    (trigger, global)
}

/// Turns a Ghostty action such as `goto_split:left` into `"Goto split: left"`.
fn humanize_action(action: &str) -> String {
    let (verb, arg) = match action.split_once(':') {
        Some((v, a)) => (v, Some(a)),
        None => (action, None),
    };
    let mut words = verb.replace('_', " ");
    if let Some(first) = words.chars().next() {
        let cap: String = first.to_uppercase().collect();
        words.replace_range(..first.len_utf8(), &cap);
    }
    match arg {
        Some(a) if !a.is_empty() => format!("{words}: {}", a.replace('_', " ")),
        _ => words,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../tests/fixtures/shortcuts/ghostty.txt");

    #[test]
    fn ghostty_names_are_readable() {
        let out = read(FIXTURE);
        assert_eq!(out.skipped, 0);
        assert_eq!(out.shortcuts.len(), 4);
        let split = out
            .shortcuts
            .iter()
            .find(|s| s.keys.to_string() == "ctrl+opt+left")
            .unwrap();
        assert_eq!(split.app, "Ghostty");
        assert_eq!(split.name, "Goto split: left");
        assert!(out.shortcuts.iter().all(|s| !s.name.contains("Copy to clipboard")));
        assert!(out.shortcuts.iter().all(|s| !s.name.contains("Paste from clipboard")));
    }
}
