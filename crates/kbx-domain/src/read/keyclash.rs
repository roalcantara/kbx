//! Keyclash JSON report reader.

use std::path::PathBuf;

use serde::Deserialize;

use crate::keys::Keys;
use crate::read::{Read, ReadError, non_empty};
use crate::shortcut::{Shortcut, Source};

#[derive(Deserialize)]
struct Report {
    schema_version: u32,
    #[serde(default)]
    all_shortcuts: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    action: String,
    app: String,
    bundle: Option<String>,
    detail: Option<String>,
    found_in: Option<String>,
    how_to_change: Option<String>,
    keys: Option<String>,
    typed: Option<String>,
    works: Option<String>,
    #[serde(default)]
    guess: bool,
}

/// Parses Keyclash's `--report --json` output into shortcuts.
///
/// # Errors
///
/// Returns [`ReadError`] if the JSON is invalid or uses a `schema_version` other than 1.
pub fn read(json: &str) -> Result<Read, ReadError> {
    let report: Report = serde_json::from_str(json).map_err(|e| ReadError(format!("keyclash JSON: {e}")))?;
    if report.schema_version != 1 {
        return Err(ReadError(format!(
            "unsupported keyclash schema_version {}",
            report.schema_version
        )));
    }

    let mut out = Read::default();
    for row in report.all_shortcuts {
        if row.app == "Karabiner-Elements" {
            continue;
        }
        let raw_keys = non_empty(row.typed.as_deref()).or_else(|| non_empty(row.keys.as_deref()));
        let Some(keys) = raw_keys.and_then(|raw| Keys::parse(&raw).ok()) else {
            out.skipped += 1;
            continue;
        };

        let found_in = row.found_in.as_deref().unwrap_or_default();
        let raw_detail = non_empty(row.detail.as_deref());
        let (detail, file, defined_in) = if found_in.starts_with("Menu") {
            let sub = raw_detail
                .as_deref()
                .and_then(|path| menu_submenu(path, &row.app, &row.action));
            (sub, None, raw_detail.or_else(|| non_empty(row.found_in.as_deref())))
        } else if found_in == "Config file" {
            let path = raw_detail.as_deref().map(PathBuf::from);
            (None, path, raw_detail)
        } else {
            (None, None, raw_detail.or_else(|| non_empty(row.found_in.as_deref())))
        };

        out.shortcuts.push(Shortcut {
            app: row.app,
            bundle: non_empty(row.bundle.as_deref()),
            group: None,
            name: row.action,
            detail,
            id: None,
            keys,
            system_wide: row.works.as_deref() == Some("system-wide"),
            unread_default: row.guess,
            defined_in,
            file,
            change: non_empty(row.how_to_change.as_deref()),
            source: Source::Keyclash,
        });
    }
    Ok(out)
}

/// Strips the leading app segment and trailing menu item from a `›`-separated menu path.
fn menu_submenu(path: &str, app: &str, action: &str) -> Option<String> {
    let mut parts: Vec<&str> = path.split('›').map(str::trim).filter(|s| !s.is_empty()).collect();
    if parts.first().is_some_and(|first| first.eq_ignore_ascii_case(app)) {
        parts.remove(0);
    }
    if parts.last().is_some_and(|last| last.eq_ignore_ascii_case(action)) {
        parts.pop();
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" › "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../tests/fixtures/shortcuts/keyclash.json");

    #[test]
    fn keyclash_drops_karabiner_and_bad_keys() {
        let out = read(FIXTURE).unwrap();
        assert!(out.shortcuts.iter().all(|s| s.app != "Karabiner-Elements"));
        assert_eq!(out.skipped, 1);
    }

    #[test]
    fn keyclash_refuses_another_schema() {
        let v2 = FIXTURE.replacen("\"schema_version\": 1", "\"schema_version\": 2", 1);
        let err = read(&v2).unwrap_err();
        assert!(err.0.contains("schema_version 2"), "got: {}", err.0);
    }

    #[test]
    fn keyclash_marks_system_wide_and_defaults() {
        let out = read(FIXTURE).unwrap();
        let menu_bar = out
            .shortcuts
            .iter()
            .find(|s| s.app == "macOS" && s.name == "Move focus to the menu bar")
            .unwrap();
        assert!(menu_bar.system_wide);
        assert!(menu_bar.unread_default);

        let snap = out.shortcuts.iter().find(|s| s.app == "SnapClip").unwrap();
        assert!(snap.system_wide);
        assert!(!snap.unread_default);

        let new_win = out
            .shortcuts
            .iter()
            .find(|s| s.app == "Ghostty" && s.name == "New Window")
            .unwrap();
        assert!(!new_win.system_wide);
        assert_eq!(new_win.detail.as_deref(), Some("File"));

        let cfg = out
            .shortcuts
            .iter()
            .find(|s| s.app == "Code" && s.name == "workbench.action.togglePanel")
            .unwrap();
        assert!(cfg.file.is_some());
        assert_eq!(cfg.detail, None);
    }

    #[test]
    fn broken_text_is_an_error() {
        assert!(read("not json").is_err());
    }
}
