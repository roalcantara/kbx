//! `hotkeys.json` (`fn` layer) reader.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;

use crate::keys::{Keys, Mods};
use crate::read::{Read, ReadError, non_empty};
use crate::shortcut::{Shortcut, Source};

#[derive(Deserialize)]
struct Entry {
    keys: String,
    label: String,
    group: Option<String>,
    description: Option<String>,
}

type RangeGroupKey = (Mods, Option<String>, String);

/// Parses `hotkeys.json`, collapsing 1–10 space-repeated rows into single `1-0` shortcuts.
///
/// # Errors
///
/// Returns [`ReadError`] if `json` is not valid `hotkeys.json`.
pub fn read(json: &str, file: &Path) -> Result<Read, ReadError> {
    let entries: Vec<Entry> = serde_json::from_str(json).map_err(|e| ReadError(format!("hotkeys JSON: {e}")))?;

    let mut out = Read::default();
    let mut parsed: Vec<(Shortcut, Option<(RangeGroupKey, u8)>)> = Vec::with_capacity(entries.len());
    let mut range_digits: BTreeMap<RangeGroupKey, BTreeSet<u8>> = BTreeMap::new();

    for entry in entries {
        let Ok(keys) = Keys::parse(&entry.keys) else {
            out.skipped += 1;
            continue;
        };
        let group = non_empty(entry.group.as_deref());
        let space_match = space_slot(&keys, &entry.label, group.clone());
        if let Some((ref rkey, num)) = space_match {
            range_digits.entry(rkey.clone()).or_default().insert(num);
        }
        let shortcut = Shortcut {
            app: "fn layer".to_string(),
            bundle: None,
            group,
            name: entry.label,
            detail: non_empty(entry.description.as_deref()),
            id: None,
            keys,
            system_wide: true,
            unread_default: false,
            defined_in: Some(file.display().to_string()),
            file: Some(file.to_path_buf()),
            change: None,
            source: Source::FnLayer,
        };
        parsed.push((shortcut, space_match));
    }

    let mut emitted_ranges: BTreeSet<RangeGroupKey> = BTreeSet::new();
    for (shortcut, space_match) in parsed {
        if let Some((rkey, _)) = space_match
            && range_digits.get(&rkey).is_some_and(|digits| digits.len() == 10)
        {
            if emitted_ranges.insert(rkey.clone()) {
                let (mods, group, name) = rkey;
                out.shortcuts.push(Shortcut {
                    name,
                    group,
                    detail: None,
                    keys: Keys::single(mods, "1-0"),
                    ..shortcut
                });
            }
            continue;
        }
        out.shortcuts.push(shortcut);
    }

    Ok(out)
}

/// Checks if a single-chord digit shortcut is one of a `space 1..=10` family.
fn space_slot(keys: &Keys, label: &str, group: Option<String>) -> Option<(RangeGroupKey, u8)> {
    let [chord] = keys.chords() else {
        return None;
    };
    let num: u8 = match chord.key.as_str() {
        "1" => 1,
        "2" => 2,
        "3" => 3,
        "4" => 4,
        "5" => 5,
        "6" => 6,
        "7" => 7,
        "8" => 8,
        "9" => 9,
        "0" => 10,
        _ => return None,
    };
    let needle = format!("space {num}");
    if !label.contains(&needle) {
        return None;
    }
    let collapsed = label.replacen(&needle, "space 1–10", 1);
    Some(((chord.mods, group, collapsed), num))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    const FIXTURE: &str = include_str!("../../tests/fixtures/shortcuts/hotkeys.json");

    #[test]
    fn spaces_are_one_row() {
        let out = read(FIXTURE, Path::new("hotkeys.json")).unwrap();
        assert_eq!(out.skipped, 0);
        assert_eq!(out.shortcuts.len(), 3);
        let spaces = &out.shortcuts[0];
        assert_eq!(spaces.app, "fn layer");
        assert_eq!(spaces.name, "Go to space 1–10");
        assert_eq!(spaces.keys.to_string(), "fn+1-0");
        assert_eq!(spaces.group.as_deref(), Some("Spaces"));
        assert!(spaces.system_wide);
    }

    #[test]
    fn broken_text_is_an_error() {
        assert!(read("not json", Path::new("hotkeys.json")).is_err());
    }
}
