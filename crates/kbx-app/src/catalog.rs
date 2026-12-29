//! The catalog: what kbx offers — its actions, each screen's keys, the words it shows and the rules for
//! which shortcuts can be active together — compiled in from `assets/catalog.toml`, overridden key by
//! key from `~/.config/kbx/config.toml`.

use std::collections::BTreeMap;

use gpui_kit::{Keystroke, OperatingSystem};
use kbx_domain::contexts::Contexts;
use serde::Deserialize;

/// The catalog as shipped.
const CATALOG: &str = include_str!("../assets/catalog.toml");

/// The actions kbx knows how to run; a catalog names exactly these.
pub const ACTION_IDS: [&str; 17] = [
    "details",
    "actions",
    "filter",
    "refresh",
    "collapse",
    "collapse-all",
    "expand",
    "expand-all",
    "move-shortcut",
    "copy-change-list",
    "copy-keys",
    "copy-name",
    "open-definition",
    "quit",
    "remove-move",
    "add-to-plan",
    "cancel",
];

/// The keys a screen may map, in the order the footer shows them. An action's own keys cannot be one of them.
pub const SCREEN_KEYS: [&str; 4] = ["enter", "cmd-enter", "cmd-backspace", "escape"];

/// An action.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    /// Its label.
    pub label: String,
    /// The keys that run it anywhere in the panel.
    pub keys: Option<String>,
}

/// A screen's keys: a key of [`SCREEN_KEYS`] → an action id.
pub type ScreenKeys = BTreeMap<String, String>;

/// The screens that map keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// A shortcut is selected.
    Shortcuts,
    /// A collapsed app heading is selected.
    Heading,
    /// The Planned filter.
    Planned,
    /// The move pane.
    Move,
}

impl Screen {
    /// Every screen.
    pub const ALL: [Self; 4] = [Self::Shortcuts, Self::Heading, Self::Planned, Self::Move];

    /// Its table's name in the catalog.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Shortcuts => "shortcuts",
            Self::Heading => "heading",
            Self::Planned => "planned",
            Self::Move => "move",
        }
    }

    /// The keys it can map: ⌘⌫ deletes text outside the Planned filter, and Esc goes back everywhere but in the move
    /// pane, which captures every other key as the shortcut's new ones.
    #[must_use]
    pub fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Shortcuts | Self::Heading => &["enter", "cmd-enter"],
            Self::Planned => &["enter", "cmd-enter", "cmd-backspace"],
            Self::Move => &["enter", "escape"],
        }
    }
}

/// Every screen's keys.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(missing_docs, reason = "each field is the screen of the same name")]
pub struct Screens {
    pub shortcuts: ScreenKeys,
    pub heading: ScreenKeys,
    pub planned: ScreenKeys,
    #[serde(rename = "move")]
    pub move_pane: ScreenKeys,
}

/// The panels' own words.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    /// The Theme… row.
    pub theme: String,
    /// The search field's placeholder.
    pub search: String,
}

/// The words kbx shows; `{name}` is filled in with [`fill`].
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(missing_docs, reason = "catalog.toml describes each message by its text")]
pub struct Messages {
    pub copied: String,
    pub paste_hint: String,
    pub ready: String,
    pub results: String,
    pub one_result: String,
    pub refreshing_status: String,
    pub theme_chosen: String,
    pub theme_weak: String,
    pub open_missing: String,
    pub editor_failed: String,
    pub theme_save_failed: String,
    pub hotkey_failed: String,
    pub themes_seed_failed: String,
    pub config_colors_ignored: String,
    pub config_unknown_ignored: String,
    pub config_editor_ignored: String,
    pub search_shortcuts: String,
    pub all_apps: String,
    pub in_front: String,
    pub active_now: String,
    pub other_apps: String,
    pub free_keys: String,
    pub free_keys_with: String,
    pub free_none_left: String,
    pub free_note: String,
    pub not_found: String,
    pub move_title: String,
    pub move_prompt: String,
    pub move_free: String,
    pub move_free_text: String,
    pub plan_save_failed: String,
    pub empty_reading_title: String,
    pub empty_no_match_title: String,
    pub empty_plan_title: String,
    pub empty_plan_text: String,
    pub empty_failed_title: String,
    pub empty_failed_text: String,
    pub source_missing: String,
    pub source_failed: String,
    pub sources_failed: String,
    pub status_clashes_here: String,
    pub status_clashes_elsewhere: String,
    pub status_may_clash: String,
    pub status_planned: String,
    pub status_clashes_here_meaning: String,
    pub status_clashes_elsewhere_meaning: String,
    pub status_may_clash_meaning: String,
    pub status_planned_meaning: String,
    pub status_tooltip: String,
    pub status_count_tooltip: String,
    pub details_planned_line: String,
    pub details_also_uses: String,
    pub details_works: String,
    pub details_everywhere: String,
    pub details_in_app: String,
    pub details_what_it_does: String,
    pub details_defined_in: String,
    pub details_command_id: String,
    pub details_note: String,
    pub details_macos_default: String,
    pub details_how_to_change: String,
    pub details_and_more: String,
    pub use_gets_first: String,
    pub use_may_get_first: String,
    pub use_is_blocked: String,
    pub use_in_app: String,
    pub use_depends_focus: String,
    pub use_same_result: String,
    pub use_never_together: String,
    pub use_same_app: String,
}

/// The catalog.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    /// Actions, by id.
    pub actions: BTreeMap<String, Action>,
    /// Each screen's keys.
    pub screens: Screens,
    /// The action panel.
    pub panel: Panel,
    /// The words kbx shows.
    pub messages: Messages,
    /// Layer and app rules for shortcuts.
    pub contexts: Contexts,
}

/// Why a catalog is not valid.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CatalogError {
    /// The TOML does not have the catalog's shape.
    #[error("{0}")]
    Shape(String),
    /// A value is out of bounds.
    #[error("{0}")]
    Invalid(String),
}

/// The shipped catalog's words, parsed once: for the notices raised before config.toml's overrides are read
/// (close-out D8). config.toml cannot be trusted to word its own errors.
#[must_use]
pub fn shipped_messages() -> &'static Messages {
    static SHIPPED: std::sync::OnceLock<Messages> = std::sync::OnceLock::new();
    SHIPPED.get_or_init(|| Catalog::default().messages)
}

impl Default for Catalog {
    /// The catalog as shipped; a unit test proves it valid.
    #[expect(clippy::expect_used, reason = "the compiled-in catalog is checked by a unit test")]
    fn default() -> Self {
        let table: toml::Table = toml::from_str(CATALOG).expect("catalog.toml is TOML");
        Self::from_table(table).expect("catalog.toml is valid")
    }
}

impl Catalog {
    /// A catalog from a TOML table, validated.
    ///
    /// # Errors
    ///
    /// The table is not a catalog, or a value is out of bounds.
    pub fn from_table(table: toml::Table) -> Result<Self, CatalogError> {
        let catalog: Self = toml::Value::Table(table)
            .try_into()
            .map_err(|error: toml::de::Error| CatalogError::Shape(error.message().to_owned()))?;
        catalog.validate()?;
        Ok(catalog)
    }

    /// A screen's keys.
    #[must_use]
    pub fn screen(&self, screen: Screen) -> &ScreenKeys {
        let s = &self.screens;
        match screen {
            Screen::Shortcuts => &s.shortcuts,
            Screen::Heading => &s.heading,
            Screen::Planned => &s.planned,
            Screen::Move => &s.move_pane,
        }
    }

    /// An action's label; the id itself if the catalog has none (validation prevents it).
    #[must_use]
    pub fn label<'a>(&'a self, id: &'a str) -> &'a str {
        self.actions.get(id).map_or(id, |action| action.label.as_str())
    }

    /// The shipped catalog with `overrides` (config.toml's catalog tables) applied one leaf at a
    /// time: a leaf is kept only if the whole catalog still validates; a rejected leaf becomes a
    /// notice and keeps its default.
    ///
    /// # Panics
    ///
    /// The compiled-in catalog is not TOML; a unit test proves it is.
    #[must_use]
    pub fn load(overrides: &toml::Table) -> (Self, Vec<String>) {
        let defaults = Self::default();
        #[expect(clippy::expect_used, reason = "the compiled-in catalog is checked by a unit test")]
        let mut merged: toml::Table = toml::from_str(CATALOG).expect("catalog.toml is TOML");
        let mut notices = Vec::new();
        for (path, value) in leaves(overrides) {
            let name = path.join(".");
            let mut candidate = merged.clone();
            set_leaf(&mut candidate, &path, value);
            match Self::from_table(candidate.clone()) {
                Ok(_) => merged = candidate,
                Err(error) => notices.push(format!("Ignored {name} in config.toml: {error}")),
            }
        }
        // Every kept leaf left the catalog valid, so this cannot fail; the defaults are the fallback.
        (Self::from_table(merged).unwrap_or(defaults), notices)
    }

    fn validate(&self) -> Result<(), CatalogError> {
        let invalid = |message: String| Err(CatalogError::Invalid(message));
        let names: Vec<&str> = self.actions.keys().map(String::as_str).collect();
        let mut expected = ACTION_IDS.to_vec();
        expected.sort_unstable();
        if names != expected {
            return invalid(format!("actions must be exactly {}", ACTION_IDS.join(", ")));
        }
        let mut bound: Vec<(String, &str)> = Vec::new();
        for (id, action) in &self.actions {
            let Some(keys) = &action.keys else { continue };
            let Some(normal) = normalize(keys) else {
                return invalid(format!("actions.{id}.keys: {keys} is not a key"));
            };
            if SCREEN_KEYS
                .iter()
                .any(|screen_key| normalize(screen_key).as_deref() == Some(normal.as_str()))
            {
                return invalid(format!("actions.{id}.keys: {keys} belongs to the screens"));
            }
            if let Some((_, other)) = bound.iter().find(|(k, _)| *k == normal) {
                return invalid(format!("actions.{id}.keys: {keys} is already {other}'s"));
            }
            bound.push((normal, id));
        }
        for screen in Screen::ALL {
            let name = screen.name();
            for (key, value) in self.screen(screen) {
                if !screen.keys().contains(&key.as_str()) {
                    return invalid(format!(
                        "screens.{name}: {key} is not one of {}",
                        screen.keys().join(", ")
                    ));
                }
                if !self.actions.contains_key(value) {
                    return invalid(format!("screens.{name}.{key}: {value} is not an action"));
                }
            }
        }
        for (app, icon) in &self.contexts.icons {
            if !crate::assets::has_icon(icon) {
                return invalid(format!("contexts.icons.{app}: no icon {icon}"));
            }
        }
        Ok(())
    }
}

/// `keys` as a canonical keystroke (modifiers in a fixed order), or `None` if it does not parse
/// or is more than one keystroke.
#[must_use]
pub fn normalize(keys: &str) -> Option<String> {
    if keys.contains(char::is_whitespace) {
        return None;
    }
    let keystroke = Keystroke::parse_with_os(keys, OperatingSystem::Mac).ok()?;
    if keystroke.key.is_empty() {
        return None;
    }
    let m = keystroke.modifiers;
    Some(format!(
        "{}{}{}{}{}",
        if m.control { "ctrl-" } else { "" },
        if m.alt { "alt-" } else { "" },
        if m.shift { "shift-" } else { "" },
        if m.platform { "cmd-" } else { "" },
        keystroke.key
    ))
}

/// `template` with each `{name}` replaced by its value.
#[must_use]
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    values.iter().fold(template.to_owned(), |text, (name, value)| {
        text.replace(&format!("{{{name}}}"), value)
    })
}

/// Every leaf of `table` (a value that is not a table) with its path, in the file's order.
fn leaves(table: &toml::Table) -> Vec<(Vec<String>, toml::Value)> {
    let mut out = Vec::new();
    for (key, value) in table {
        match value {
            toml::Value::Table(inner) => {
                for (mut path, leaf) in leaves(inner) {
                    path.insert(0, key.clone());
                    out.push((path, leaf));
                }
            }
            leaf => out.push((vec![key.clone()], leaf.clone())),
        }
    }
    out
}

/// Sets `path` in `table` to `value`, creating the tables on the way.
fn set_leaf(table: &mut toml::Table, path: &[String], value: toml::Value) {
    let Some((last, parents)) = path.split_last() else {
        return;
    };
    let mut node = table;
    for key in parents {
        let next = node
            .entry(key.clone())
            .or_insert_with(|| toml::Value::Table(toml::Table::new()));
        if !next.is_table() {
            *next = toml::Value::Table(toml::Table::new());
        }
        let toml::Value::Table(inner) = next else { return };
        node = inner;
    }
    node.insert(last.clone(), value);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ships_a_valid_catalog() {
        let catalog = Catalog::default();
        assert_eq!(catalog.actions.len(), ACTION_IDS.len());
        assert_eq!(catalog.actions["move-shortcut"].keys.as_deref(), Some("cmd-e"));
        assert_eq!(catalog.screen(Screen::Planned)["cmd-enter"], "copy-change-list");
    }

    fn with(edit: impl FnOnce(&mut toml::Table)) -> Result<Catalog, CatalogError> {
        let mut table: toml::Table = toml::from_str(CATALOG).unwrap();
        edit(&mut table);
        Catalog::from_table(table)
    }

    fn set(table: &mut toml::Table, path: &[&str], value: toml::Value) {
        let (last, parents) = path.split_last().unwrap();
        let mut node = table;
        for key in parents {
            node = node.get_mut(*key).unwrap().as_table_mut().unwrap();
        }
        node.insert((*last).to_owned(), value);
    }

    #[test]
    fn rejects_what_kbx_cannot_run() {
        let cases: [(&[&str], toml::Value); 7] = [
            (&["actions", "refresh", "keys"], "cmd-".into()),
            (&["actions", "refresh", "keys"], "cmd-k".into()),
            (&["actions", "refresh", "keys"], "enter".into()),
            (&["screens", "shortcuts", "enter"], "fly".into()),
            (&["screens", "shortcuts", "tab"], "details".into()),
            (&["screens", "shortcuts", "cmd-backspace"], "details".into()),
            (&["screens", "planned", "escape"], "details".into()),
        ];
        for (path, value) in cases {
            let result = with(|t| set(t, path, value.clone()));
            assert!(
                matches!(result, Err(CatalogError::Invalid(_))),
                "{path:?} = {value}: {result:?}"
            );
        }
    }

    #[test]
    fn fills_message_templates() {
        assert_eq!(fill("{count} results", &[("count", "12")]), "12 results");
        assert_eq!(fill("{a} of {b}", &[("a", "1"), ("b", "2")]), "1 of 2");
        assert_eq!(fill("no names", &[("a", "1")]), "no names");
    }

    fn overrides(text: &str) -> toml::Table {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn overrides_a_label_a_key_and_a_screen_key() {
        let (catalog, notices) = Catalog::load(&overrides(
            "[actions.copy-keys]\nlabel = \"Yank\"\n[actions.refresh]\nkeys = \"cmd-shift-m\"\n[screens.shortcuts]\ncmd-enter = \"copy-keys\"\n",
        ));
        assert!(notices.is_empty(), "{notices:?}");
        assert_eq!(catalog.actions["copy-keys"].label, "Yank");
        assert_eq!(catalog.actions["refresh"].keys.as_deref(), Some("cmd-shift-m"));
        assert_eq!(catalog.screen(Screen::Shortcuts)["cmd-enter"], "copy-keys");
    }

    #[test]
    fn falls_back_key_by_key_with_a_notice() {
        let (catalog, notices) = Catalog::load(&overrides(
            "[actions.copy-keys]\nlabel = \"Yank\"\n[actions.refresh]\nkeys = \"cmd-k\"\n",
        ));
        assert_eq!(catalog.actions["copy-keys"].label, "Yank", "the good key is kept");
        assert_eq!(
            catalog.actions["refresh"].keys.as_deref(),
            Some("cmd-r"),
            "the bad key falls back"
        );
        assert_eq!(notices.len(), 1, "{notices:?}");
        assert!(notices[0].contains("actions.refresh.keys"), "{notices:?}");
    }

    #[test]
    fn an_unknown_context_icon_is_refused() {
        let result = with(|t| set(t, &["contexts", "icons", "zsh"], "no-such-icon".into()));
        assert!(matches!(result, Err(CatalogError::Invalid(_))), "{result:?}");
    }

    #[test]
    fn contexts_can_be_overridden() {
        let (catalog, notices) = Catalog::load(&overrides("[contexts]\nhosts = [\"Ghostty\"]\n"));
        assert!(notices.is_empty(), "{notices:?}");
        assert_eq!(catalog.contexts.hosts, ["Ghostty"]);
        assert_eq!(catalog.contexts.everywhere, ["fn layer", "macOS", "Raycast"]);
        assert_eq!(catalog.contexts.inside, ["zsh", "neovim"]);
    }
}
