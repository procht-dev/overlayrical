use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Wry,
};

use crate::window;

const MENU_TOGGLE_LOCK: &str = "toggle_lock";
const MENU_TOGGLE_VISIBILITY: &str = "toggle_visibility";
const MENU_SETTINGS: &str = "settings";
#[cfg(feature = "updater")]
const MENU_CHECK_UPDATES: &str = "check_updates";
const MENU_QUIT: &str = "quit";

/// Managed handles to dynamic tray menu items so labels stay in sync with state.
pub struct TrayHandles {
    pub toggle_lock: MenuItem<Wry>,
    pub toggle_visibility: MenuItem<Wry>,
    #[cfg(feature = "updater")]
    pub check_updates: MenuItem<Wry>,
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
    #[cfg(feature = "updater")]
    let check_updates = MenuItem::with_id(
        app,
        MENU_CHECK_UPDATES,
        "Check for Updates...",
        true,
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit Overlayrical", true, None::<&str>)?;

    #[cfg(feature = "updater")]
    let menu = Menu::with_items(
        app,
        &[
            &toggle_lock,
            &toggle_visibility,
            &settings,
            &check_updates,
            &separator,
            &quit,
        ],
    )?;

    #[cfg(not(feature = "updater"))]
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
        #[cfg(feature = "updater")]
        check_updates,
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
            #[cfg(feature = "updater")]
            MENU_CHECK_UPDATES => {
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = window::open_settings(&handle).await;
                    crate::updater::spawn_manual_check_if_idle(&handle);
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

/// Updates the System Tray's update menu item text when a non-skipped release is available.
#[cfg(feature = "updater")]
pub fn sync_update_label(app: &AppHandle, available_version: Option<&str>) {
    if let Some(handles) = app.try_state::<TrayHandles>() {
        let label = match available_version {
            Some(ver) => format!("Update Available (v{ver})..."),
            None => "Check for Updates...".to_string(),
        };
        let _ = handles.check_updates.set_text(label);
    }
}
