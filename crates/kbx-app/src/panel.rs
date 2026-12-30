//! The resident panel: an accessory app without a Dock icon, one floating window shown by a
//! global hotkey and hidden when it loses focus (ADR 0004).

use std::time::{Duration, Instant};

use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{
    ActivationPolicy, AnyWindowHandle, App, AppContext as _, AsyncApp, Bounds, Entity, Subscription, Task,
    WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions,
};

use crate::catalog::Catalog;
use crate::config::Config;
use crate::keys::key_bindings;
use crate::mac;
use crate::shortcuts_view::{Seen, ShortcutsView};
use crate::trace;
use crate::ui::design::{design, pixels};

/// How long a deactivation must last before the panel hides.
const BLUR_SETTLE: Duration = Duration::from_millis(100);

/// The hotkey that shows the panel: ⌥K.
#[must_use]
pub fn hotkey() -> HotKey {
    HotKey::new(Some(Modifiers::ALT), Code::KeyK)
}

/// The panel window: above other windows, centred, without a title bar; not on screen yet in the `background`.
#[must_use]
pub fn window_options(background: bool, cx: &App) -> WindowOptions {
    let w = &design().components.window;
    WindowOptions {
        kind: WindowKind::PopUp,
        titlebar: None,
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            // The frame is in the platform's points and is fixed before the window has a rem
            // size; everything inside it is laid out in rems and follows the base font.
            gpui_kit::size(pixels(w.width), pixels(w.height)),
            cx,
        ))),
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        focus: !background,
        show: !background,
        // GPUI's windows are square: the panel draws its own rounded surface on a clear window (D1).
        window_background: WindowBackgroundAppearance::Transparent,
        ..WindowOptions::default()
    }
}

/// Requests to show the panel, each with its time.
pub type Shows = (UnboundedSender<Instant>, UnboundedReceiver<Instant>);

/// Why the panel could not open.
#[derive(Debug, thiserror::Error)]
#[error("cannot open the panel window: {0}")]
pub struct PanelError(String);

/// Opens the panel, registers the hotkey, and keeps both alive for the app's lifetime; the task
/// ends once the panel is open, and dropping it before that cancels the opening. A hotkey
/// that cannot be registered — usually because another app holds ⌥K — joins `notices`, which
/// the panel shows as notifications: the panel still works when shown by starting kbx again.
///
/// In the `background` the panel stays hidden until it is asked for. `shows` carries those requests: the hotkey's, and
/// those of whoever holds its sender.
///
/// # Errors
///
/// The window cannot be opened.
pub fn open(
    config: Config,
    mut notices: Vec<String>,
    background: bool,
    shows: Shows,
    cx: &mut App,
) -> Task<Result<(), PanelError>> {
    let (catalog, catalog_notices) = Catalog::load(config.overrides());
    notices.extend(config.notices().iter().cloned());
    notices.extend(catalog_notices);
    cx.bind_keys(key_bindings(&catalog, cx));
    cx.set_activation_policy(ActivationPolicy::Accessory);

    let initial_seen = Seen {
        front: mac::front_app(),
        running: mac::running_apps(),
    };
    let opening = gpui_kit::open_window(window_options(background, cx), cx, {
        let catalog = catalog.clone();
        move |window, cx| cx.new(|cx| ShortcutsView::new(config, catalog, initial_seen, window, cx))
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        let (window, view) = opening.await.map_err(|error| PanelError(error.to_string()))?;
        cx.update(|cx| run(window, &view, &catalog, notices, background, shows, cx));
        Ok(())
    })
}

/// Serves the open panel: `shows` and the hotkey show it, losing focus hides it, and `notices` appear in it once it is
/// on screen.
fn run(
    window: AnyWindowHandle,
    view: &Entity<ShortcutsView>,
    catalog: &Catalog,
    mut notices: Vec<String>,
    background: bool,
    (sender, mut shows): Shows,
    cx: &mut App,
) {
    let hide_on_blur = hide_on_blur(view, window, cx);

    // The manager must live on the main thread for the app's lifetime; the task below owns it.
    let manager = match register_hotkey() {
        Ok(manager) => Some(manager),
        Err(error) => {
            let notice = crate::catalog::fill(&catalog.messages.hotkey_failed, &[("error", &error.to_string())]);
            notices.push(notice);
            None
        }
    };
    // Without its hotkey a hidden kbx could not be reached, nor say why.
    if !background || manager.is_none() {
        let _ = sender.unbounded_send(Instant::now());
    }
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state() == HotKeyState::Pressed {
            // The receiver lives as long as the app; a failed send means it is quitting.
            let _ = sender.unbounded_send(Instant::now());
        }
    }));
    let view = view.clone();
    cx.spawn(async move |cx: &mut AsyncApp| {
        let _keep = (manager, hide_on_blur);
        while let Some(pressed) = shows.next().await {
            cx.update(|cx| {
                // Read macOS's frontmost app BEFORE activating kbx itself.
                let seen = Seen {
                    front: mac::front_app(),
                    running: mac::running_apps(),
                };
                cx.activate(true);
                // The window lives as long as the app.
                let _ = window.update(cx, |_, window, cx| {
                    view.update(cx, |v, cx| v.shown(seen, window, cx));
                    window.activate_window();
                    for notice in notices.drain(..) {
                        window.push_notification(notice, cx);
                    }
                    trace::shown(pressed, window, cx);
                });
            });
        }
    })
    .detach();
}

fn register_hotkey() -> global_hotkey::Result<GlobalHotKeyManager> {
    let manager = GlobalHotKeyManager::new()?;
    manager.register(hotkey())?;
    Ok(manager)
}

/// Hides the app whenever the panel window stops being the active one.
fn hide_on_blur(view: &Entity<ShortcutsView>, window: AnyWindowHandle, cx: &mut App) -> Option<Subscription> {
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |_, cx| {
                cx.observe_window_activation(window, |_, window, cx| {
                    if window.is_window_active() {
                        return;
                    }
                    // Showing the app again after a hide delivers one stale deactivation before
                    // the activation it asked for. Hide only if the window is still inactive
                    // once that settles.
                    cx.spawn_in(window, async move |_view, cx| {
                        cx.background_executor().timer(BLUR_SETTLE).await;
                        let _ = cx.update(|window, cx| {
                            if !window.is_window_active() {
                                cx.hide();
                            }
                        });
                    })
                    .detach();
                })
            })
        })
        .ok()
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::*;

    #[gpui_kit::test]
    fn the_background_shows_no_window(cx: &mut TestAppContext) {
        for background in [false, true] {
            let options = cx.read(|cx| window_options(background, cx));
            assert_eq!((options.show, options.focus), (!background, !background));
        }
    }
}
