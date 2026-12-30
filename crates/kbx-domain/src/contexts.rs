//! Layers and context rules deciding whether two shortcuts can be active together.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::keys::Keys;
use crate::shortcut::Shortcut;

/// The layer rules, app aliases, change hints and fallback icons, loaded from `catalog.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contexts {
    /// Apps/contexts active everywhere, in precedence order (first gets keys first).
    pub everywhere: Vec<String>,
    /// Contexts active only inside a host app (e.g. shell, terminal editor).
    pub inside: Vec<String>,
    /// Host apps that can run `inside` contexts.
    pub hosts: Vec<String>,
    /// Apps the owner configures (same-app clashes are `MayClash`, rule 3).
    pub configured: Vec<String>,
    /// Hosts whose shortcuts' focus conditions are unknown (host-vs-inside is `MayClash`, rule 5).
    pub unclear: Vec<String>,
    /// Standard macOS key combinations that always mean the same result across layers (rule 1).
    pub same_result: Vec<Keys>,
    /// Mapping from source app/section name to canonical display name.
    pub names: BTreeMap<String, String>,
    /// Where to change an app's shortcuts, by canonical app name.
    pub change: BTreeMap<String, String>,
    /// Lucide icon names for contexts that have no macOS app bundle icon.
    pub icons: BTreeMap<String, String>,
}

/// Which context layer a shortcut belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// Always active; receives keys before any app.
    Everywhere,
    /// Active while its app is in front.
    App,
    /// Active inside a host app.
    Inside,
}

impl Contexts {
    /// Whether `app` is a named member of the Everywhere layer.
    #[must_use]
    pub fn is_everywhere(&self, app: &str) -> bool {
        self.everywhere.iter().any(|a| a == app)
    }

    /// Position of `app` in the Everywhere layer (smaller = gets keys first).
    #[must_use]
    pub fn everywhere_rank(&self, app: &str) -> usize {
        self.everywhere
            .iter()
            .position(|a| a == app)
            .unwrap_or(self.everywhere.len())
    }

    /// Whether `app` belongs to the Inside layer.
    #[must_use]
    pub fn is_inside(&self, app: &str) -> bool {
        self.inside.iter().any(|a| a == app)
    }

    /// Whether `app` is a host that runs Inside contexts.
    #[must_use]
    pub fn is_host(&self, app: &str) -> bool {
        self.hosts.iter().any(|a| a == app)
    }

    /// Whether `app` is configured by the owner (same-app duplicates are `MayClash`).
    #[must_use]
    pub fn is_configured(&self, app: &str) -> bool {
        self.configured.iter().any(|a| a == app)
    }

    /// Whether `app` is a host whose shortcut conditions are unclear (`MayClash` over Inside).
    #[must_use]
    pub fn is_unclear(&self, app: &str) -> bool {
        self.unclear.iter().any(|a| a == app)
    }

    /// Canonical display name for a source app or section name.
    #[must_use]
    pub fn canonical_name<'a>(&'a self, name: &'a str) -> &'a str {
        if let Some(mapped) = self.names.get(name) {
            return mapped.as_str();
        }
        if let Some((_, mapped)) = self.names.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)) {
            return mapped.as_str();
        }
        name
    }

    /// The layer of `shortcut`. A `system_wide` shortcut is `Everywhere`, whatever its app.
    #[must_use]
    pub fn layer(&self, shortcut: &Shortcut) -> Layer {
        if shortcut.system_wide || self.is_everywhere(&shortcut.app) {
            Layer::Everywhere
        } else if self.is_inside(&shortcut.app) {
            Layer::Inside
        } else {
            Layer::App
        }
    }

    /// Whether two shortcuts can be active at the same time.
    #[must_use]
    pub fn together(&self, a: &Shortcut, b: &Shortcut) -> bool {
        if a.app == b.app {
            return true;
        }
        match (self.layer(a), self.layer(b)) {
            (Layer::Everywhere, _) | (_, Layer::Everywhere) => true,
            (Layer::App, Layer::App) | (Layer::Inside, Layer::Inside) => false,
            (Layer::App, Layer::Inside) => self.is_host(&a.app),
            (Layer::Inside, Layer::App) => self.is_host(&b.app),
        }
    }
}

/// Resolves an app's display name from known shortcuts by bundle id, else `contexts.names`, else `name`.
#[must_use]
pub fn app_of(shortcuts: &[Shortcut], contexts: &Contexts, name: &str, bundle: Option<&str>) -> String {
    if let Some(bid) = bundle
        && let Some(found) = shortcuts.iter().find(|s| s.bundle.as_deref() == Some(bid))
    {
        return contexts.canonical_name(&found.app).to_string();
    }
    contexts.canonical_name(name).to_string()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::keys::Keys;
    use crate::shortcut::{Shortcut, Source};

    pub(crate) fn sample_contexts() -> Contexts {
        Contexts {
            everywhere: vec!["fn layer".into(), "macOS".into(), "Raycast".into()],
            inside: vec!["zsh".into(), "neovim".into()],
            hosts: vec!["Ghostty".into(), "VS Code".into()],
            configured: vec![
                "VS Code".into(),
                "Ghostty".into(),
                "neovim".into(),
                "zsh".into(),
                "fn layer".into(),
                "macOS".into(),
            ],
            unclear: vec!["VS Code".into()],
            same_result: vec![
                Keys::parse("cmd+m").unwrap(),
                Keys::parse("shift+cmd+/").unwrap(),
                Keys::parse("cmd+`").unwrap(),
            ],
            names: BTreeMap::from([
                ("Code".into(), "VS Code".into()),
                ("vscode".into(), "VS Code".into()),
                ("ghostty".into(), "Ghostty".into()),
                ("macos".into(), "macOS".into()),
                ("raycast".into(), "Raycast".into()),
            ]),
            change: BTreeMap::from([
                ("Ghostty".into(), "~/.config/ghostty/config".into()),
                ("zsh".into(), "your zsh config".into()),
                ("neovim".into(), "your neovim config".into()),
                ("fn layer".into(), "your dots repo, which generates hotkeys.json".into()),
                ("Raycast".into(), "Raycast Settings › Extensions".into()),
            ]),
            icons: BTreeMap::from([
                ("zsh".into(), "terminal".into()),
                ("neovim".into(), "square-code".into()),
                ("fn layer".into(), "keyboard".into()),
                ("macOS".into(), "command".into()),
                ("Raycast".into(), "zap".into()),
            ]),
        }
    }

    fn sc(app: &str, bundle: Option<&str>, system_wide: bool) -> Shortcut {
        Shortcut {
            app: app.into(),
            bundle: bundle.map(str::to_string),
            group: None,
            name: "Action".into(),
            detail: None,
            id: None,
            keys: Keys::parse("cmd+k").unwrap(),
            system_wide,
            unread_default: false,
            defined_in: None,
            file: None,
            change: None,
            source: Source::Keyclash,
        }
    }

    #[test]
    fn together_follows_the_layers() {
        let ctx = sample_contexts();
        let fn_layer = sc("fn layer", None, true);
        let macos = sc("macOS", None, true);
        let snap_global = sc("SnapClip", None, true);
        let finder = sc("Finder", None, false);
        let notes = sc("Notes", None, false);
        let ghostty = sc("Ghostty", None, false);
        let vscode = sc("VS Code", None, false);
        let zsh = sc("zsh", None, false);
        let nvim = sc("neovim", None, false);

        assert_eq!(ctx.layer(&snap_global), Layer::Everywhere);
        assert!(ctx.together(&fn_layer, &finder));
        assert!(ctx.together(&macos, &zsh));
        assert!(ctx.together(&snap_global, &notes));
        assert!(!ctx.together(&finder, &notes));
        assert!(!ctx.together(&zsh, &nvim));
        assert!(ctx.together(&zsh, &ghostty));
        assert!(ctx.together(&zsh, &vscode));
        assert!(!ctx.together(&zsh, &finder));
        assert!(ctx.together(&finder, &finder));
    }

    #[test]
    fn the_front_app_is_found_by_its_bundle() {
        let ctx = sample_contexts();
        let shortcuts = vec![sc("VS Code", Some("com.microsoft.VSCode"), false)];
        assert_eq!(
            app_of(&shortcuts, &ctx, "Code", Some("com.microsoft.VSCode")),
            "VS Code"
        );
        assert_eq!(app_of(&shortcuts, &ctx, "Code", None), "VS Code");
        assert_eq!(app_of(&shortcuts, &ctx, "Finder", None), "Finder");
    }
}
