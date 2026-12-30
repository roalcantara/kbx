//! Merges the five sources into one deterministic list of shortcuts.

use std::collections::{BTreeMap, BTreeSet};

use crate::contexts::Contexts;
use crate::shortcut::{Shortcut, Source};

/// Combines shortcuts from all available sources, applying source precedence, notes enrichment,
/// command-id labelling, uninstalled-app filtering, and deduplication.
#[must_use]
pub fn merge(
    read: &BTreeMap<Source, Vec<Shortcut>>,
    contexts: &Contexts,
    installed: &BTreeSet<String>,
) -> Vec<Shortcut> {
    let mut live_apps: BTreeSet<String> = BTreeSet::new();
    let mut merged: Vec<Shortcut> = Vec::new();

    for source in Source::ALL {
        if source == Source::Notes {
            continue;
        }
        let Some(rows) = read.get(&source) else {
            continue;
        };
        for raw in rows {
            let mut item = normalize_app(raw, contexts);
            live_apps.insert(item.app.clone());
            if is_command_id(&item.name) {
                item.id = Some(item.name.clone());
            }

            // Menu items from Keyclash beat Ghostty's own config rows on the same keys.
            if source == Source::Ghostty
                && merged
                    .iter()
                    .any(|m| m.source == Source::Keyclash && m.app == item.app && m.keys == item.keys)
            {
                continue;
            }

            // A human label and an internal command id on the same app + keys collapse into one row.
            if merge_id_with_label(&mut merged, &item) {
                continue;
            }

            merged.push(item);
        }
    }

    if let Some(note_rows) = read.get(&Source::Notes) {
        for raw in note_rows {
            let note = normalize_app(raw, contexts);
            if live_apps.contains(&note.app) {
                for row in &mut merged {
                    if row.app == note.app && row.keys == note.keys {
                        if row.group.is_none() && note.group.is_some() {
                            row.group.clone_from(&note.group);
                        }
                        if row.detail.is_none() && note.detail.is_some() {
                            row.detail.clone_from(&note.detail);
                        }
                        if row.id.as_deref() == Some(row.name.as_str()) {
                            row.name.clone_from(&note.name);
                        }
                    }
                }
            } else if contexts.is_inside(&note.app)
                || contexts.is_everywhere(&note.app)
                || installed.contains(&note.app.to_lowercase())
            {
                merged.push(note);
            }
        }
    }

    for row in &mut merged {
        if row.id.as_deref() == Some(row.name.as_str()) {
            row.name = humanize_command_id(&row.name);
        }
    }

    dedup_identical(merged)
}

fn normalize_app(raw: &Shortcut, contexts: &Contexts) -> Shortcut {
    let mut item = raw.clone();
    item.app = contexts.canonical_name(&item.app).to_string();
    if contexts.is_everywhere(&item.app) {
        item.system_wide = true;
    }
    item
}

/// If `merged` already holds a complementary label/id pair for `(item.app, item.keys)`,
/// folds `item` into it and returns `true`.
fn merge_id_with_label(merged: &mut [Shortcut], item: &Shortcut) -> bool {
    let item_is_id = item.id.as_deref() == Some(item.name.as_str());
    for existing in merged.iter_mut() {
        if existing.app != item.app || existing.keys != item.keys {
            continue;
        }
        let existing_is_id = existing.id.as_deref() == Some(existing.name.as_str());
        if item_is_id && !existing_is_id && existing.id.is_none() {
            existing.id.clone_from(&item.id);
            if existing.file.is_none() {
                existing.file.clone_from(&item.file);
            }
            if existing.change.is_none() {
                existing.change.clone_from(&item.change);
            }
            return true;
        }
        if !item_is_id && existing_is_id {
            existing.name.clone_from(&item.name);
            if item.detail.is_some() {
                existing.detail.clone_from(&item.detail);
            }
            return true;
        }
    }
    false
}

/// Removes duplicate shortcuts with identical `(app, name, group, keys)`, preserving first order.
fn dedup_identical(items: Vec<Shortcut>) -> Vec<Shortcut> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let key = (
            item.app.clone(),
            item.name.clone(),
            item.group.clone(),
            item.keys.clone(),
        );
        if seen.insert(key) {
            out.push(item);
        }
    }
    out
}

/// Whether `name` looks like a dotted command identifier (e.g. `workbench.action.togglePanel`).
fn is_command_id(name: &str) -> bool {
    let mut segments = name.split('.');
    let Some(first) = segments.next() else {
        return false;
    };
    let Some(second) = segments.next() else {
        return false;
    };
    if first.is_empty() || second.is_empty() {
        return false;
    }
    name.split('.')
        .all(|seg| !seg.is_empty() && seg.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
}

/// Turns a command id like `workbench.action.togglePanel` into `"Toggle Panel"`.
fn humanize_command_id(id: &str) -> String {
    let tail = id.rsplit('.').next().unwrap_or(id);
    let mut words: Vec<String> = Vec::new();
    let mut current = String::new();
    for ch in tail.chars() {
        if ch == '_' || ch == '-' {
            if !current.is_empty() {
                words.push(capitalize(&current));
                current.clear();
            }
        } else if ch.is_ascii_uppercase() && !current.is_empty() {
            words.push(capitalize(&current));
            current.clear();
            current.push(ch);
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        words.push(capitalize(&current));
    }
    words.join(" ")
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out: String = first.to_uppercase().collect();
    out.push_str(chars.as_str());
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::Path;

    use super::*;
    use crate::contexts::tests::sample_contexts;
    use crate::read;
    use crate::shortcut::{Shortcut, Source};

    pub(crate) fn fixture_merged() -> Vec<Shortcut> {
        let mut by_source = BTreeMap::new();
        by_source.insert(
            Source::Keyclash,
            read::keyclash::read(include_str!("../tests/fixtures/shortcuts/keyclash.json"))
                .unwrap()
                .shortcuts,
        );
        by_source.insert(
            Source::FnLayer,
            read::hotkeys::read(
                include_str!("../tests/fixtures/shortcuts/hotkeys.json"),
                Path::new("hotkeys.json"),
            )
            .unwrap()
            .shortcuts,
        );
        by_source.insert(
            Source::Ghostty,
            read::ghostty::read(include_str!("../tests/fixtures/shortcuts/ghostty.txt")).shortcuts,
        );
        by_source.insert(
            Source::Neovim,
            read::neovim::read(include_str!("../tests/fixtures/shortcuts/neovim.json"))
                .unwrap()
                .shortcuts,
        );
        by_source.insert(
            Source::Notes,
            read::notes::read(
                include_str!("../tests/fixtures/shortcuts/shortcuts.yaml"),
                Path::new("shortcuts.yaml"),
            )
            .unwrap()
            .shortcuts,
        );
        let installed: BTreeSet<String> = ["ghostty", "finder", "notes", "preview"]
            .into_iter()
            .map(str::to_string)
            .collect();
        merge(&by_source, &sample_contexts(), &installed)
    }

    #[test]
    fn a_menu_name_beats_ghosttys_own() {
        let all = fixture_merged();
        let matches: Vec<_> = all
            .iter()
            .filter(|s| s.app == "Ghostty" && s.keys.to_string() == "cmd+=")
            .collect();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].name, "Increase Font Size");
    }

    #[test]
    fn a_vs_code_label_beats_its_id() {
        let all = fixture_merged();
        let matches: Vec<_> = all
            .iter()
            .filter(|s| s.app == "VS Code" && s.keys.to_string() == "shift+cmd+p")
            .collect();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].name, "Command Palette");
        assert_eq!(matches[0].id.as_deref(), Some("workbench.action.showCommands"));
    }

    #[test]
    fn an_unlabelled_id_uses_the_note_or_reads_well() {
        let all = fixture_merged();
        let panel = all
            .iter()
            .find(|s| s.app == "VS Code" && s.keys.to_string() == "cmd+j")
            .unwrap();
        assert_eq!(panel.name, "Toggle Panel");
        assert_eq!(panel.id.as_deref(), Some("workbench.action.togglePanel"));

        let quick = all
            .iter()
            .find(|s| s.app == "VS Code" && s.keys.to_string() == "cmd+p")
            .unwrap();
        assert_eq!(quick.name, "Go to File");
        assert_eq!(quick.id.as_deref(), Some("workbench.action.quickOpen"));
    }

    #[test]
    fn notes_only_name_live_apps() {
        let all = fixture_merged();
        let quick = all
            .iter()
            .find(|s| s.app == "VS Code" && s.keys.to_string() == "cmd+p")
            .unwrap();
        assert_eq!(quick.group.as_deref(), Some("Navigation"));
        assert!(
            all.iter()
                .all(|s| !(s.app == "VS Code" && s.keys.to_string() == "opt+shift+z"))
        );
    }

    #[test]
    fn notes_show_zsh_and_raycast() {
        let all = fixture_merged();
        assert!(all.iter().any(|s| s.app == "zsh" && s.name == "Reverse search history"));
        assert!(all.iter().any(|s| s.app == "Raycast" && s.name == "Clipboard History"));
    }

    #[test]
    fn notes_leave_out_apps_not_installed() {
        let all = fixture_merged();
        assert!(all.iter().all(|s| !s.app.eq_ignore_ascii_case("amethyst")));
    }

    #[test]
    fn identical_rows_are_one() {
        let all = fixture_merged();
        let count = all
            .iter()
            .filter(|s| s.app == "Ghostty" && s.name == "New Window" && s.keys.to_string() == "cmd+n")
            .count();
        assert_eq!(count, 1);
    }
}
