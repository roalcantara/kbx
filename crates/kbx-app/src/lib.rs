//! The kbx shortcuts panel: a resident GPUI Kit app over `kbx-domain`, opened by a global hotkey.
//!
//! `main` only resolves the configuration and calls [`run`]; everything else is a module here,
//! so the UI integration tests build the same views the app shows. Only what `main` and those
//! tests use is public.

#![warn(missing_docs)]

mod assets;
pub mod catalog;
pub mod cli;
pub mod command_path;
pub mod config;
pub mod editor;
pub mod instance;
pub mod keys;
pub mod mac;
mod panel;
pub mod shortcuts_view;
pub mod theme;
mod trace;
mod ui;

use std::time::Instant;

use futures::channel::mpsc;
use gpui_kit::component::{Theme, ThemeMode, ThemeRegistry};

use crate::cli::Options;
use crate::config::Config;
use crate::instance::Instance;

/// The bundle identifier, shared by the `.app`'s `Info.plist` and GPUI's app identity.
pub const APP_ID: &str = "dev.roalcantara.kbx";

/// kbx's GPUI Kit theme, always dark (D1): built from the active theme's palette (`theme::gpui`), Inter
/// and `JetBrains` Mono, and GPUI Kit's base font size kept at the 16 points the design module counts
/// rems in. Called again after a theme change.
pub fn init_theme(cx: &mut gpui_kit::App) {
    let registry = ThemeRegistry::global_mut(cx);
    let json = theme::gpui::theme_json(&theme::active_palette());
    // The JSON is built from a palette and a UI test loads it: should it ever fail, the default dark stays.
    if registry.load_themes_from_str(&json).is_ok()
        && let Some(dark) = registry.themes().get(theme::gpui::THEME_NAME).cloned()
    {
        Theme::global_mut(cx).dark_theme = dark;
    }
    Theme::change(ThemeMode::Dark, None, cx);
    let typography = &ui::design::design().typography;
    let theme = Theme::global_mut(cx);
    theme.font_family = typography.ui.clone().into();
    theme.mono_font_family = typography.mono.clone().into();
    theme.font_size = ui::design::pixels(ui::design::POINTS_PER_REM);
    ui::notice::configure(Theme::global_mut(cx));
}

/// Makes `palette` kbx's colours now: the views' tokens, GPUI Kit's theme, and a redraw.
pub fn apply_palette(palette: theme::scheme::Palette, cx: &mut gpui_kit::App) {
    theme::set_active(palette);
    init_theme(cx);
    cx.refresh_windows();
}

/// Starts the app and blocks until it quits. `notices` are shown in the panel once it opens:
/// problems found before there was a window to report them in, such as unreadable preferences.
/// Opening the app again, or a later start that reaches `instance`, shows the panel as the hotkey does.
pub fn run(config: Config, notices: Vec<String>, options: Options, instance: Option<Instance>) {
    let (ask, asked) = mpsc::unbounded();
    if let Some(instance) = instance {
        let ask = ask.clone();
        // A failed send means the app is quitting.
        instance.listen(move || drop(ask.unbounded_send(Instant::now())));
    }
    let app = gpui_kit::application().with_assets(assets::KbAssets);
    let reopen = ask.clone();
    app.on_reopen(move |_| drop(reopen.unbounded_send(Instant::now())));
    app.run(move |cx| {
        gpui_kit::init(cx);
        cx.set_app_identity(APP_ID, "kbx");
        if let Err(error) = ui::design::load_fonts(cx) {
            #[expect(clippy::print_stderr, reason = "a font failed to load before any window exists")]
            {
                eprintln!("kbx: {error}");
            }
        }
        let mut notices = notices;
        let dir = config.themes_dir();
        if let Err(error) = theme::folder::seed(&dir) {
            // Runs before the user's catalog overrides load, so it uses the shipped catalog's words.
            let m = crate::catalog::shipped_messages();
            let notice = crate::catalog::fill(
                &m.themes_seed_failed,
                &[("dir", &dir.display().to_string()), ("error", &error.to_string())],
            );
            notices.push(notice);
        }
        let (_, palette, theme_notices) =
            theme::resolve(&dir, config.theme(), &ui::design::design().theme, config.colors());
        notices.extend(theme_notices);
        theme::set_active(palette);
        init_theme(cx);
        if options.trace {
            trace::enable(cx);
        }
        let opening = panel::open(config, notices, options.background, (ask, asked), cx);
        cx.spawn(async move |cx: &mut gpui_kit::AsyncApp| {
            if let Err(error) = opening.await {
                #[expect(
                    clippy::print_stderr,
                    reason = "the window failed to open: stderr is the only channel left"
                )]
                {
                    eprintln!("kbx: {error}");
                }
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
}
