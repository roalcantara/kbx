//! Neovim headless keymaps JSON reader.

use serde::Deserialize;

use super::{Read, ReadError, non_empty};
use crate::keys::Keys;
use crate::shortcut::{Shortcut, Source};

#[derive(Deserialize)]
struct Mapping {
    lhs: String,
    desc: Option<String>,
}

/// Parses Neovim global mappings JSON (`[{"mode":...,"lhs":...,"desc":...}]`).
///
/// # Errors
///
/// Returns [`ReadError`] if `json` is not valid JSON.
pub fn read(json: &str) -> Result<Read, ReadError> {
    let items: Vec<Mapping> = serde_json::from_str(json).map_err(|e| ReadError(format!("neovim JSON: {e}")))?;
    let mut out = Read::default();
    for item in items {
        let Some(name) = non_empty(item.desc.as_deref()) else {
            continue;
        };
        let Ok(keys) = Keys::parse_vim(&item.lhs) else {
            out.skipped += 1;
            continue;
        };
        out.shortcuts.push(Shortcut {
            app: "neovim".to_string(),
            bundle: None,
            group: None,
            name,
            detail: None,
            id: None,
            keys,
            system_wide: false,
            unread_default: false,
            defined_in: Some("neovim, read live".to_string()),
            file: None,
            change: None,
            source: Source::Neovim,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../tests/fixtures/shortcuts/neovim.json");

    #[test]
    fn neovim_reads_descriptions() {
        let out = read(FIXTURE).unwrap();
        assert_eq!(out.skipped, 0);
        assert_eq!(out.shortcuts.len(), 5);
        let redo = out.shortcuts.iter().find(|s| s.name == "Redo").unwrap();
        assert_eq!(redo.app, "neovim");
        assert_eq!(redo.keys.to_string(), "ctrl+r");
        let diag = out.shortcuts.iter().find(|s| s.name == "Search diagnostics").unwrap();
        assert_eq!(diag.keys.to_string(), "space s d");
    }

    #[test]
    fn broken_text_is_an_error() {
        assert!(read("not json").is_err());
    }
}
