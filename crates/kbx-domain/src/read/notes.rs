//! YAML notes (`shortcuts.yaml`) reader.

use std::path::Path;

use saphyr::YamlOwned;

use crate::keys::Keys;
use crate::read::{Read, ReadError, non_empty};
use crate::shortcut::{Shortcut, Source};
use crate::yaml;

const META_FIELDS: &[&str] = &[
    "id",
    "chord",
    "action",
    "title",
    "desc",
    "group",
    "tags",
    "platform",
    "links",
    "change",
    "works",
    "system_wide",
];

/// Parses the `_shortcuts` section of a notes YAML file.
///
/// # Errors
///
/// Returns [`ReadError`] if `yaml` fails to parse as YAML.
pub fn read(yaml_text: &str, file: &Path) -> Result<Read, ReadError> {
    let doc =
        yaml::load(yaml_text).map_err(|e| ReadError(format!("shortcuts YAML at {}:{}: {e}", e.line, e.column)))?;
    let Some(doc) = doc else {
        return Ok(Read::default());
    };
    let Some(YamlOwned::Mapping(sections)) = yaml::field(&doc, "_shortcuts") else {
        return Ok(Read::default());
    };

    let mut out = Read::default();
    for (section_key, section_val) in sections {
        let Some(section_name) = yaml::as_str(section_key) else {
            continue;
        };
        let Some(bindings) = yaml::field(section_val, "bindings") else {
            continue;
        };
        match bindings {
            YamlOwned::Sequence(items) => {
                for item in items {
                    read_list_item(section_name, item, file, &mut out);
                }
            }
            YamlOwned::Mapping(entries) => {
                for (key_node, val_node) in entries {
                    read_map_item(section_name, key_node, val_node, file, &mut out);
                }
            }
            _ => {}
        }
    }
    Ok(out)
}

fn resolve_name_detail(node: &YamlOwned, slug: Option<String>) -> Option<(String, Option<String>)> {
    let action = yaml::field(node, "action").and_then(|v| non_empty(yaml::as_str(v)));
    let title = yaml::field(node, "title").and_then(|v| non_empty(yaml::as_str(v)));
    let desc = yaml::field(node, "desc").and_then(|v| non_empty(yaml::as_str(v)));
    if let Some(name) = action.or(title).or(slug) {
        Some((name, desc))
    } else {
        desc.map(|d| (d, None))
    }
}

fn read_list_item(app: &str, item: &YamlOwned, file: &Path, out: &mut Read) {
    let YamlOwned::Mapping(entries) = item else {
        out.skipped += 1;
        return;
    };

    let chord_keys = yaml::field(item, "chord").and_then(|chord| {
        yaml::field(chord, "macos")
            .and_then(yaml::scalar_text)
            .or_else(|| yaml::scalar_text(chord))
    });

    let own_entry = entries.iter().find_map(|(k, v)| {
        let key_str = yaml::scalar_text(k)?;
        if META_FIELDS.contains(&key_str.as_str()) {
            None
        } else {
            Some((key_str, yaml::scalar_text(v)))
        }
    });

    let raw_keys = chord_keys.or_else(|| own_entry.as_ref().map(|(k, _)| k.clone()));
    let Some(keys) = raw_keys.and_then(|raw| Keys::parse(&raw).ok()) else {
        out.skipped += 1;
        return;
    };

    let slug = own_entry
        .and_then(|(_, v)| v)
        .filter(|s| !s.trim().is_empty())
        .or_else(|| yaml::field(item, "id").and_then(|v| non_empty(yaml::as_str(v))));

    let Some((name, detail)) = resolve_name_detail(item, slug) else {
        out.skipped += 1;
        return;
    };

    out.shortcuts.push(Shortcut {
        app: app.to_string(),
        bundle: None,
        group: yaml::field(item, "group").and_then(|v| non_empty(yaml::as_str(v))),
        name,
        detail,
        id: None,
        keys,
        system_wide: false,
        unread_default: false,
        defined_in: Some(file.display().to_string()),
        file: Some(file.to_path_buf()),
        change: yaml::field(item, "change").and_then(|v| non_empty(yaml::as_str(v))),
        source: Source::Notes,
    });
}

fn read_map_item(app: &str, key_node: &YamlOwned, val_node: &YamlOwned, file: &Path, out: &mut Read) {
    let Some(keys) = yaml::scalar_text(key_node).and_then(|raw| Keys::parse(&raw).ok()) else {
        out.skipped += 1;
        return;
    };

    let (name, detail, group) = if matches!(val_node, YamlOwned::Mapping(_)) {
        let Some((n, d)) = resolve_name_detail(val_node, None) else {
            out.skipped += 1;
            return;
        };
        let g = yaml::field(val_node, "group").and_then(|v| non_empty(yaml::as_str(v)));
        (n, d, g)
    } else if let Some(text) = yaml::scalar_text(val_node).filter(|s| !s.trim().is_empty()) {
        (text, None, None)
    } else {
        out.skipped += 1;
        return;
    };

    out.shortcuts.push(Shortcut {
        app: app.to_string(),
        bundle: None,
        group,
        name,
        detail,
        id: None,
        keys,
        system_wide: false,
        unread_default: false,
        defined_in: Some(file.display().to_string()),
        file: Some(file.to_path_buf()),
        change: None,
        source: Source::Notes,
    });
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    const FIXTURE: &str = include_str!("../../tests/fixtures/shortcuts/shortcuts.yaml");

    #[test]
    fn notes_read_lists_and_maps() {
        let out = read(FIXTURE, Path::new("shortcuts.yaml")).unwrap();
        assert_eq!(out.skipped, 1);

        let rev = out
            .shortcuts
            .iter()
            .find(|s| s.app == "zsh" && s.keys.to_string() == "ctrl+r")
            .unwrap();
        assert_eq!(rev.name, "Reverse search history");
        assert_eq!(rev.group.as_deref(), Some("Search"));

        let edit = out
            .shortcuts
            .iter()
            .find(|s| s.app == "zsh" && s.keys.to_string() == "ctrl+x ctrl+e")
            .unwrap();
        assert_eq!(edit.name, "Edit command line");

        let slug_only = out
            .shortcuts
            .iter()
            .find(|s| s.app == "zsh" && s.keys.to_string() == "opt+b")
            .unwrap();
        assert_eq!(slug_only.name, "backward-word");

        let ray = out.shortcuts.iter().find(|s| s.app == "raycast").unwrap();
        assert_eq!(ray.name, "Clipboard History");
        assert_eq!(ray.keys.to_string(), "ctrl+opt+cmd+c");

        let fill = out
            .shortcuts
            .iter()
            .find(|s| s.app == "macos" && s.name == "Fill")
            .unwrap();
        assert_eq!(fill.keys.to_string(), "fn+ctrl+f");
    }

    #[test]
    fn broken_text_is_an_error() {
        assert!(read("a: [b", Path::new("shortcuts.yaml")).is_err());
    }
}
