//! Pure text readers for the five shortcut sources.

use crate::shortcut::Shortcut;

pub mod ghostty;
pub mod hotkeys;
pub mod keyclash;
pub mod neovim;
pub mod notes;

/// Why a source's text could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ReadError(pub String);

/// Shortcuts parsed from a source together with the count of skipped malformed entries.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Read {
    /// Valid shortcuts extracted from the source.
    pub shortcuts: Vec<Shortcut>,
    /// Number of individual entries skipped due to invalid keys or structure.
    pub skipped: usize,
}

/// Trims `text` and returns `None` if blank.
pub(crate) fn non_empty(text: Option<&str>) -> Option<String> {
    text.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}
