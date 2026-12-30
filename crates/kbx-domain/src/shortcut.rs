//! Shortcut model and source identities.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::keys::Keys;

/// Which source produced a shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// Keyclash JSON report (`keyclash --report --json`).
    Keyclash,
    /// `fn`-layer `hotkeys.json`.
    FnLayer,
    /// Ghostty `ghostty +list-keybinds`.
    Ghostty,
    /// Neovim headless keymaps.
    Neovim,
    /// YAML notes file (`shortcuts.yaml`).
    Notes,
}

impl Source {
    /// All five sources in stable display/merge order.
    pub const ALL: [Self; 5] = [Self::Keyclash, Self::FnLayer, Self::Ghostty, Self::Neovim, Self::Notes];

    /// Human-readable source label used in notices and status lines.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Keyclash => "Keyclash",
            Self::FnLayer => "fn layer",
            Self::Ghostty => "Ghostty",
            Self::Neovim => "Neovim",
            Self::Notes => "Notes",
        }
    }
}

/// One keyboard shortcut read from a source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shortcut {
    /// Display name of the app or context (e.g. `"Ghostty"`, `"macOS"`, `"zsh"`).
    pub app: String,
    /// macOS bundle identifier, when known.
    pub bundle: Option<String>,
    /// Optional subgroup within an app (e.g. `"Spaces"`, `"Search"`).
    pub group: Option<String>,
    /// Human-readable name of the action.
    pub name: String,
    /// Menu submenu path (without app or item) or short description.
    pub detail: Option<String>,
    /// Internal command identifier (such as VS Code's `workbench.action.*`).
    pub id: Option<String>,
    /// Canonical key combination or sequence.
    pub keys: Keys,
    /// Whether this shortcut works system-wide in every app.
    pub system_wide: bool,
    /// Whether this is an unread macOS default (`guess` in Keyclash).
    pub unread_default: bool,
    /// Where the shortcut is defined (human-readable label or path).
    pub defined_in: Option<String>,
    /// Local file path where the shortcut is defined, if applicable.
    pub file: Option<PathBuf>,
    /// Instructions or path for changing the shortcut.
    pub change: Option<String>,
    /// The source that supplied this shortcut.
    pub source: Source,
}

#[cfg(test)]
pub(crate) fn test_shortcut(app: &str, name: &str, keys: &str) -> Shortcut {
    Shortcut {
        app: app.into(),
        bundle: None,
        group: None,
        name: name.into(),
        detail: None,
        id: None,
        keys: Keys::parse(keys).unwrap(),
        system_wide: false,
        unread_default: false,
        defined_in: None,
        file: None,
        change: None,
        source: Source::Keyclash,
    }
}

#[cfg(test)]
pub(crate) fn generated_shortcuts(count: usize) -> Vec<Shortcut> {
    let apps = [
        "Ghostty", "VS Code", "Finder", "Notes", "Preview", "macOS", "zsh", "neovim", "fn layer",
    ];
    let mods = ["cmd", "shift+cmd", "opt+cmd", "ctrl+opt", "ctrl+shift", "fn"];
    let keys: Vec<char> = "abcdefghijklmnopqrstuvwxyz1234567890".chars().collect();
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let app = apps[i % apps.len()];
        let m = mods[(i / apps.len()) % mods.len()];
        let k = keys[(i / (apps.len() * mods.len())) % keys.len()];
        out.push(test_shortcut(
            app,
            &format!("Toggle Split Action {i}"),
            &format!("{m}+{k}"),
        ));
    }
    out
}
