use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Wry,
};

use crate::window;

const MENU_TOGGLE_LOCK: &str = "toggle_lock";
const MENU_TOGGLE_VISIBILITY: &str = "toggle_visibility";
const MENU_SETTINGS: &str = "settings";
const MENU_QUIT: &str = "quit";

/// Managed handles to dynamic tray menu items so labels stay in sync with state.
pub struct TrayHandles {
    pub toggle_lock: MenuItem<Wry>,
    pub toggle_visibility: MenuItem<Wry>,
}

/// Creates the System Tray icon, context menu, and click/menu event handlers.
pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let toggle_lock = MenuItem::with_id(
        app,
        MENU_TOGGLE_LOCK,
        "Unlock Overlay (Edit Mode)",
        true,
        None::<&str>,
    )?;
    let toggle_visibility =
        MenuItem::with_id(app, MENU_TOGGLE_VISIBILITY, "Hide Overlay", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, MENU_SETTINGS, "Settings", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit Overlayrical", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &toggle_lock,
            &toggle_visibility,
            &settings,
            &separator,
            &quit,
        ],
    )?;

    app.manage(TrayHandles {
        toggle_lock,
        toggle_visibility,
    });

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("Overlayrical — Lyrics Overlay")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_TOGGLE_LOCK => {
                let _ = window::toggle_lock_mode(app);
            }
            MENU_TOGGLE_VISIBILITY => {
                let _ = window::toggle_visibility(app);
            }
            MENU_SETTINGS => {
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = window::open_settings(&handle).await;
                });
            }
            MENU_QUIT => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = window::toggle_lock_mode(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}
