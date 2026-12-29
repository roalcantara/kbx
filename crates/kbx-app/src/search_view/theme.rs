//! Theme…, over the shared picker (`shortcuts_view/theme.rs`).

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Context, Window};

use super::{Overlay, SearchView};
use crate::actions::Submenu;
use crate::shortcuts_view::theme::ThemePicker;
use crate::ui::action_panel::matches;

impl SearchView {
    /// Previews the theme under the selection, while Theme… is open; a broken theme is skipped.
    pub(super) fn preview_selected_theme(&mut self, cx: &mut Context<Self>) {
        if self.navigator.overlay() != Overlay::Actions(Some(Submenu::Theme)) {
            return;
        }
        let page = self.current_page(cx);
        let visible = matches(&page.page, "");
        let command = visible.get(self.panel_selected).and_then(|&(s, r)| page.command(s, r));
        if let Some(crate::actions::PanelCommand::Theme(id)) = command {
            ThemePicker::preview(&self.config, id, cx);
        }
    }

    /// ↵ on a theme: draws with it, saves it in config.toml and says so; a weak theme also says why.
    pub(super) fn keep_theme(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let notices = match self.themes.keep(&self.config, &self.catalog.messages, id, cx) {
            Ok(notices) => notices,
            Err(why) => return window.push_notification(why, cx),
        };
        self.show_overlay(Overlay::None, window, cx);
        for notice in notices {
            window.push_notification(notice, cx);
        }
    }

    /// Leaving Theme… without ↵ (Esc, or the panel hiding): restores the theme kbx had when it opened.
    pub fn cancel_theme_preview(&mut self, cx: &mut App) {
        self.themes.cancel(cx);
    }
}
