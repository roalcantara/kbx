//! Planned shortcut moves, persistence in `plan.json`, and Markdown change-list export.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::contexts::Contexts;
use crate::keys::Keys;
use crate::shortcut::Shortcut;

const PLAN_VERSION: u32 = 1;
const DEFAULT_CHANGE_IN: &str = "System Settings › Keyboard › Keyboard Shortcuts… › App Shortcuts";

/// One planned move of a shortcut from `from` keys to `to` keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    /// Canonical app name.
    pub app: String,
    /// Shortcut action name.
    pub name: String,
    /// Current keys of the shortcut.
    pub from: Keys,
    /// Planned replacement keys.
    pub to: Keys,
}

impl Move {
    /// Whether this move refers to `shortcut` at its original keys.
    #[must_use]
    pub fn matches(&self, shortcut: &Shortcut) -> bool {
        self.app == shortcut.app && self.name == shortcut.name && self.from == shortcut.keys
    }
}

#[derive(Serialize, Deserialize)]
struct PlanFile {
    version: u32,
    moves: Vec<Move>,
}

/// Planned moves, kept in the order they were added.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    moves: Vec<Move>,
}

impl Plan {
    /// Loads `plan.json`, setting aside a damaged or incompatible file as `plan.json.bad`.
    #[must_use]
    pub fn load(path: &Path) -> (Self, Option<String>) {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return (Self::default(), None),
            Err(err) => {
                return (
                    Self::default(),
                    Some(format!("Could not read {}: {err}", path.display())),
                );
            }
        };

        let parsed: Result<PlanFile, String> = serde_json::from_str::<PlanFile>(&text)
            .map_err(|err| err.to_string())
            .and_then(|file| {
                if file.version == PLAN_VERSION {
                    Ok(file)
                } else {
                    Err(format!("unsupported plan version {}", file.version))
                }
            });

        match parsed {
            Ok(file) => (Self { moves: file.moves }, None),
            Err(reason) => {
                let bad = bad_path(path);
                let _ = fs::rename(path, &bad);
                (
                    Self::default(),
                    Some(format!("Set damaged plan aside as {}: {reason}", bad.display())),
                )
            }
        }
    }

    /// Writes `plan.json` atomically via a temporary file in the same directory.
    ///
    /// # Errors
    ///
    /// Returns any filesystem I/O error creating, writing, or renaming the file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let payload = PlanFile {
            version: PLAN_VERSION,
            moves: self.moves.clone(),
        };
        write_json_atomic(path, &payload)
    }

    /// All planned moves in insertion order.
    #[must_use]
    pub fn moves(&self) -> &[Move] {
        &self.moves
    }

    /// Whether no moves are currently planned.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.moves.is_empty()
    }

    /// Where a move from `from` to `to` really goes: a row for spaces 1 to 10 keeps its digits.
    #[must_use]
    pub fn target_keys(from: &Keys, to: Keys) -> Keys {
        if let [from_chord] = from.chords()
            && from_chord.key == "1-0"
            && let [to_chord] = to.chords()
        {
            return Keys::single(to_chord.mods, "1-0");
        }
        to
    }

    /// Plans a move for `shortcut` to `to`, replacing any existing move; setting `to == shortcut.keys` removes it.
    pub fn set(&mut self, shortcut: &Shortcut, to: Keys) {
        let target = Self::target_keys(&shortcut.keys, to);
        if target == shortcut.keys {
            self.moves.retain(|m| !m.matches(shortcut));
            return;
        }
        if let Some(existing) = self.moves.iter_mut().find(|m| m.matches(shortcut)) {
            existing.to = target;
        } else {
            self.moves.push(Move {
                app: shortcut.app.clone(),
                name: shortcut.name.clone(),
                from: shortcut.keys.clone(),
                to: target,
            });
        }
    }

    /// Removes `planned` from the plan.
    pub fn remove(&mut self, planned: &Move) {
        self.moves
            .retain(|m| !(m.app == planned.app && m.name == planned.name && m.from == planned.from));
    }

    /// Returns the planned target keys for `shortcut`, if any.
    #[must_use]
    pub fn target(&self, shortcut: &Shortcut) -> Option<&Keys> {
        self.moves.iter().find(|m| m.matches(shortcut)).map(|m| &m.to)
    }

    /// Drops moves that have already been applied in `shortcuts`: the shortcut has the new keys and no longer the old
    /// ones. An action that already had both keeps its move.
    pub fn settle(&mut self, shortcuts: &[Shortcut]) {
        self.moves.retain(|m| {
            shortcuts.iter().any(|s| m.matches(s))
                || !shortcuts
                    .iter()
                    .any(|s| s.app == m.app && s.name == m.name && s.keys == m.to)
        });
    }

    /// Returns moves whose original shortcut is no longer present in `shortcuts`.
    #[must_use]
    pub fn missing(&self, shortcuts: &[Shortcut]) -> Vec<&Move> {
        self.moves
            .iter()
            .filter(|m| !shortcuts.iter().any(|s| m.matches(s)))
            .collect()
    }

    /// Formats all planned moves as a Markdown change list.
    #[must_use]
    pub fn change_list(&self, shortcuts: &[Shortcut], contexts: &Contexts) -> String {
        let mut out = String::from("# Shortcut changes\n");
        for planned in &self.moves {
            let found = shortcuts.iter().find(|s| planned.matches(s));
            let suffix = if found.is_none() { " (Not found)" } else { "" };
            let where_to_change = found
                .and_then(|s| s.change.as_deref())
                .or_else(|| contexts.change.get(&planned.app).map(String::as_str))
                .or_else(|| found.and_then(|s| s.defined_in.as_deref()))
                .unwrap_or(DEFAULT_CHANGE_IN);
            let _ = write!(
                out,
                "\n- {}: {}{}\n  {} → {}\n  Change in: {}\n",
                planned.app,
                planned.name,
                suffix,
                planned.from.pretty(),
                planned.to.pretty(),
                where_to_change,
            );
        }
        out
    }
}

/// Serializes `value` as pretty JSON into a temporary file beside `path` and renames it into place.
pub(crate) fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let json = serde_json::to_string_pretty(value).map_err(io::Error::other)?;
    let mut temp = NamedTempFile::new_in(parent)?;
    temp.write_all(json.as_bytes())?;
    temp.write_all(b"\n")?;
    temp.flush()?;
    temp.persist(path).map_err(|err| err.error)?;
    Ok(())
}

fn bad_path(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map_or_else(|| "plan.json".into(), std::ffi::OsStr::to_os_string);
    name.push(".bad");
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contexts::tests::sample_contexts;
    use crate::keys::Keys;
    use crate::shortcut::test_shortcut as make_shortcut;

    #[test]
    fn survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plan.json");
        let sc = make_shortcut("Ghostty", "New Window", "ctrl opt n");
        let mut plan = Plan::default();
        plan.set(&sc, Keys::parse("ctrl opt m").unwrap());
        plan.save(&path).unwrap();

        let (loaded, notice) = Plan::load(&path);
        assert_eq!(notice, None);
        assert_eq!(loaded, plan);
        assert_eq!(loaded.target(&sc), Some(&Keys::parse("ctrl opt m").unwrap()));
    }

    #[test]
    fn sets_a_damaged_plan_aside() {
        let dir = tempfile::tempdir().unwrap();
        let missing_path = dir.path().join("missing.json");
        let (empty, notice) = Plan::load(&missing_path);
        assert_eq!(empty, Plan::default());
        assert_eq!(notice, None);

        let path = dir.path().join("plan.json");
        std::fs::write(&path, "{oops").unwrap();
        let (loaded, notice) = Plan::load(&path);
        assert_eq!(loaded, Plan::default());
        assert!(notice.is_some());
        let bad = dir.path().join("plan.json.bad");
        assert_eq!(std::fs::read_to_string(&bad).unwrap(), "{oops");
    }

    #[test]
    fn sets_another_version_plan_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plan.json");
        std::fs::write(&path, r#"{"version":99,"moves":[]}"#).unwrap();
        let (loaded, notice) = Plan::load(&path);
        assert_eq!(loaded, Plan::default());
        assert!(notice.is_some());
        assert!(dir.path().join("plan.json.bad").exists());
    }

    #[test]
    fn an_applied_move_leaves_the_plan() {
        let orig = make_shortcut("Ghostty", "New Window", "ctrl opt n");
        let applied = make_shortcut("Ghostty", "New Window", "ctrl opt m");
        let other = make_shortcut("Finder", "Quick Preview", "opt space");

        let mut plan = Plan::default();
        plan.set(&orig, Keys::parse("ctrl opt m").unwrap());
        plan.set(&other, Keys::parse("ctrl opt p").unwrap());

        plan.settle(&[applied]);
        assert_eq!(plan.target(&orig), None);
        assert_eq!(plan.moves().len(), 1);
        let missing = plan.missing(&[]);
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].name, "Quick Preview");
    }

    #[test]
    fn a_move_to_the_actions_other_keys_stays() {
        let first = make_shortcut("Ghostty", "New Window", "ctrl opt n");
        let second = make_shortcut("Ghostty", "New Window", "cmd n");
        let mut plan = Plan::default();
        plan.set(&first, second.keys.clone());
        plan.settle(&[first, second]);
        assert_eq!(plan.moves().len(), 1, "nothing was applied yet");
    }

    #[test]
    fn a_range_moves_as_one() {
        let spaces = make_shortcut("fn layer", "Go to space 1–10", "fn 1-0");
        let mut plan = Plan::default();
        plan.set(&spaces, Keys::parse("ctrl opt 3").unwrap());
        assert_eq!(plan.target(&spaces).unwrap().to_string(), "ctrl+opt+1-0");
    }

    #[test]
    fn writes_the_change_list() {
        let ctx = sample_contexts();
        let sc = make_shortcut("Ghostty", "New Window", "ctrl opt n");
        let mut plan = Plan::default();
        plan.set(&sc, Keys::parse("ctrl opt m").unwrap());

        let list = plan.change_list(&[sc], &ctx);
        assert_eq!(
            list,
            "# Shortcut changes\n\n- Ghostty: New Window\n  ⌃ ⌥ N → ⌃ ⌥ M\n  Change in: ~/.config/ghostty/config\n"
        );
    }
}
