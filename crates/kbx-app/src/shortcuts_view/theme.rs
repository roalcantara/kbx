//! Theme…: the themes listed from the folder, previewed as the selection moves, kept with ↵ and saved by name in
//! config.toml, restored when the list closes without one.

use gpui_kit::{App, Hsla};

use crate::catalog::{Messages, fill};
use crate::config::Config;
use crate::theme::folder;
use crate::theme::scheme::Palette;
use crate::ui::action_panel::{PanelRow, RowLead};

/// A theme as Theme… lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeRow {
    /// Its id: the file stem config.toml names.
    pub id: String,
    /// Its label.
    pub label: String,
    /// Its mauve, blue, green and peach.
    pub swatch: Vec<Hsla>,
    /// Why the file is not a theme.
    pub broken: Option<String>,
    /// The theme in use.
    pub current: bool,
}

impl ThemeRow {
    /// Its row in the panel: a broken theme is dimmed and says why.
    #[must_use]
    pub fn row(&self) -> PanelRow {
        PanelRow {
            label: self
                .broken
                .as_ref()
                .map_or_else(|| self.label.clone(), |why| format!("{} — {why}", self.label)),
            lead: Some(RowLead::Swatch(self.swatch.clone())),
            checked: self.current,
            muted: self.broken.is_some(),
            ..PanelRow::default()
        }
    }
}

/// The themes on offer, the one in use, and the one to restore while another is previewed.
#[derive(Debug)]
pub struct ThemePicker {
    /// The theme files, read when the list opens.
    pub rows: Vec<ThemeRow>,
    id: String,
    before: Option<Palette>,
}

impl ThemePicker {
    /// The picker on config.toml's theme, else DESIGN.md's default.
    #[must_use]
    pub fn new(config: &Config) -> Self {
        Self {
            rows: Vec::new(),
            id: config
                .theme()
                .map_or_else(|| crate::ui::design::design().theme.clone(), str::to_owned),
            before: None,
        }
    }

    /// Re-reads the themes folder.
    pub fn reload(&mut self, config: &Config) {
        self.rows = folder::list(&config.themes_dir())
            .into_iter()
            .map(|entry| {
                let label = entry.label().to_owned();
                let (swatch, broken) = match &entry.scheme {
                    Ok(scheme) => (
                        ["mauve", "blue", "green", "peach"]
                            .iter()
                            .map(|role| scheme.palette.role(role).hsla())
                            .collect(),
                        None,
                    ),
                    Err(why) => (Vec::new(), Some(why.clone())),
                };
                ThemeRow {
                    current: entry.id == self.id,
                    id: entry.id,
                    label,
                    swatch,
                    broken,
                }
            })
            .collect();
    }

    /// Opening the list: remembers the theme in use, to restore it; the row of that theme, to select.
    pub fn begin(&mut self) -> usize {
        self.before = Some(crate::theme::active_palette());
        self.rows.iter().position(|t| t.current).unwrap_or(0)
    }

    /// `id`'s palette with config.toml's `[colors]` on top, or why it cannot be used.
    fn palette(config: &Config, id: &str) -> Result<(String, Palette), String> {
        let scheme = folder::load(&config.themes_dir(), id)?;
        let mut palette = scheme.palette;
        let _ = palette.apply(config.colors());
        Ok((scheme.label, palette))
    }

    /// Draws with theme `id` for now; a broken theme is skipped.
    pub fn preview(config: &Config, id: &str, cx: &mut App) {
        if let Ok((_, palette)) = Self::palette(config, id) {
            crate::apply_palette(palette, cx);
        }
    }

    /// Draws with theme `id` and saves it in config.toml; what to say about it, a weak theme also why.
    ///
    /// # Errors
    ///
    /// The file is not a theme: the one in use stays.
    pub fn keep(&mut self, config: &Config, m: &Messages, id: &str, cx: &mut App) -> Result<Vec<String>, String> {
        let (label, palette) = Self::palette(config, id)?;
        let weak = crate::theme::legibility::first_failure(&palette);
        crate::apply_palette(palette, cx);
        id.clone_into(&mut self.id);
        self.before = None;
        let mut notices = vec![fill(&m.theme_chosen, &[("name", &label)])];
        if let Some(failure) = weak {
            notices.push(fill(&m.theme_weak, &[("name", &label), ("failure", &failure)]));
        }
        if let Err(error) = config.save_theme(id) {
            notices.push(fill(
                &m.theme_save_failed,
                &[
                    ("file", &config.preferences().display().to_string()),
                    ("error", &error.to_string()),
                ],
            ));
        }
        Ok(notices)
    }

    /// Closing the list without ↵: restores the theme kbx had when it opened.
    pub fn cancel(&mut self, cx: &mut App) {
        if let Some(palette) = self.before.take() {
            crate::apply_palette(palette, cx);
        }
    }
}
