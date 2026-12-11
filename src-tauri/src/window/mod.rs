pub mod geometry;

use std::sync::{Mutex, OnceLock};

use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_store::StoreExt;

pub use self::geometry::{
    bounds_fit_monitors, collect_monitor_rects, compute_settings_position,
    compute_taskbar_dock_rect, MonitorRect, SavedWindowBounds,
};
use crate::{
    shortcut,
    state::{
        emit_to_active_windows, lock_or_recover, OverlayState, OverlayStatus, DEFAULT_SHORTCUT,
        EVENT_MODE_CHANGED, EVENT_SETTINGS_TAB, EVENT_SETTINGS_VISIBILITY, MAIN_WINDOW_LABEL,
        SETTINGS_STORE_FILE, SETTINGS_WINDOW_LABEL,
    },
    tray::TrayHandles,
};

const SETTINGS_LOGICAL_WIDTH: f64 = 368.0;
const SETTINGS_LOGICAL_HEIGHT: f64 = 560.0;
const SETTINGS_LOGICAL_GAP: f64 = 10.0;

static ACTIVE_SETTINGS_TAB: Mutex<Option<String>> = Mutex::new(None);
static SETTINGS_CREATE_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

fn settings_create_lock() -> &'static tokio::sync::Mutex<()> {
    SETTINGS_CREATE_LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

/// Restores saved `windowBounds` and `shortcut` from `settings.json` if present.
/// Returns the shortcut string to register (falling back to `DEFAULT_SHORTCUT`).
pub fn restore_saved_settings(app: &AppHandle) -> String {
    let Ok(store) = app.store(SETTINGS_STORE_FILE) else {
        return DEFAULT_SHORTCUT.to_string();
    };

    let dock_mode = store
        .get("dockMode")
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "floating".to_string());

    if dock_mode == "taskbar" {
        let align = store
            .get("taskbarAlign")
            .and_then(|v| v.as_str().map(str::to_string));
        let width = store.get("taskbarWidth").and_then(|v| v.as_f64());
        let _ = apply_dock_mode(app.clone(), "taskbar".to_string(), align, width);
    } else if let Some(bounds_val) = store.get("windowBounds") {
        if let Ok(bounds) = serde_json::from_value::<SavedWindowBounds>(bounds_val) {
            if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
                let monitors = collect_monitor_rects(&window);
                if bounds_fit_monitors(bounds.x, bounds.y, bounds.width, bounds.height, &monitors) {
                    let _ = window.set_size(PhysicalSize::new(bounds.width, bounds.height));
                    let _ = window.set_position(PhysicalPosition::new(bounds.x, bounds.y));
                }
            }
        }
    }

    store
        .get("shortcut")
        .and_then(|v| v.as_str().map(str::trim).map(str::to_string))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_SHORTCUT.to_string())
}

/// Lazily creates the detached Settings window off the Win32 main thread.
/// On Windows (WebView2), calling `WebviewWindowBuilder::build()` synchronously on the
/// main UI thread deadlocks; executing inside `spawn_blocking` from an async context
/// lets the main message loop pump freely while avoiding duplicate builds via a mutex.
async fn ensure_settings_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    if let Some(existing) = app.get_webview_window(SETTINGS_WINDOW_LABEL) {
        return Ok(existing);
    }

    let _guard = settings_create_lock().lock().await;
    if let Some(existing) = app.get_webview_window(SETTINGS_WINDOW_LABEL) {
        return Ok(existing);
    }

    let app_clone = app.clone();
    let win = tokio::task::spawn_blocking(move || {
        // Use clean "index.html" (never "#settings" in WebviewUrl::App, which can 404 on
        // production custom-protocol builds). The frontend identifies the window synchronously
        // via `getCurrentWindow().label === "settings"`.
        let win = WebviewWindowBuilder::new(
            &app_clone,
            SETTINGS_WINDOW_LABEL,
            WebviewUrl::App("index.html".into()),
        )
        .title("Overlayrical Settings")
        .inner_size(SETTINGS_LOGICAL_WIDTH, SETTINGS_LOGICAL_HEIGHT)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .build()
        .map_err(|e| format!("failed to create settings window: {e}"))?;

        let win_clone = win.clone();
        let app_for_close = app_clone.clone();
        win.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = win_clone.hide();
                let _ = app_for_close.emit_to(SETTINGS_WINDOW_LABEL, EVENT_SETTINGS_VISIBILITY, false);
            }
        });

        Ok::<WebviewWindow, String>(win)
    })
    .await
    .map_err(|e| format!("settings window builder task failed: {e}"))??;

    Ok(win)
}

fn position_settings_relative_to_main(app: &AppHandle, settings_win: &WebviewWindow) {
    let Some(main_win) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };
    let Ok(main_pos) = main_win.outer_position() else {
        return;
    };
    let Ok(main_size) = main_win.outer_size() else {
        return;
    };
    let scale = main_win.scale_factor().unwrap_or(1.0);

    let work_area = main_win
        .current_monitor()
        .ok()
        .flatten()
        .map(|m| {
            let wa = m.work_area();
            MonitorRect {
                x: wa.position.x,
                y: wa.position.y,
                width: wa.size.width,
                height: wa.size.height,
            }
        })
        .unwrap_or(MonitorRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        });

    let desired_w = (SETTINGS_LOGICAL_WIDTH * scale).round() as u32;
    let desired_h = (SETTINGS_LOGICAL_HEIGHT * scale).round() as u32;
    let margin_px = (16.0 * scale).round() as u32;
    let max_h = work_area.height.saturating_sub(margin_px).max(320);
    let max_w = work_area.width.saturating_sub(margin_px).max(300);
    let settings_w = desired_w.min(max_w);
    let settings_h = desired_h.min(max_h);

    let _ = settings_win.set_size(PhysicalSize::new(settings_w, settings_h));

    let main_rect = MonitorRect {
        x: main_pos.x,
        y: main_pos.y,
        width: main_size.width,
        height: main_size.height,
    };

    let gap_px = (SETTINGS_LOGICAL_GAP * scale).round() as i32;
    let (x, y) = compute_settings_position(main_rect, (settings_w, settings_h), work_area, gap_px);
    let _ = settings_win.set_position(PhysicalPosition::new(x, y));
}

pub fn hide_settings_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(SETTINGS_WINDOW_LABEL) {
        let _ = win.hide();
        let _ = app.emit_to(SETTINGS_WINDOW_LABEL, EVENT_SETTINGS_VISIBILITY, false);
    }
}

/// Opens (or focuses) the detached Settings window on the requested tab (`"settings"` | `"apps"` | `"lyrics"`),
/// positioned reactively relative to the main lyrics overlay inside the monitor work area.
pub async fn show_settings_window(app: &AppHandle, tab: &str) -> Result<(), String> {
    // Store requested tab BEFORE lazily creating the window so initial `get_settings_tab`
    // sees the right tab with zero first-open race.
    *lock_or_recover(&ACTIVE_SETTINGS_TAB) = Some(tab.to_string());

    let win = ensure_settings_window(app).await?;
    position_settings_relative_to_main(app, &win);
    let _ = win.unminimize();
    let _ = win.set_always_on_top(true);
    let _ = win.show();
    let _ = win.set_focus();

    let _ = app.emit_to(SETTINGS_WINDOW_LABEL, EVENT_SETTINGS_VISIBILITY, true);
    let _ = app.emit_to(SETTINGS_WINDOW_LABEL, EVENT_SETTINGS_TAB, tab);
    Ok(())
}

/// Applies the lock state to the main overlay window (`set_ignore_cursor_events`),
/// updates the tray menu label, auto-hides the detached settings panel when locking,
/// and broadcasts `overlay://mode-changed`.
pub fn apply_lock_state(app: &AppHandle, locked: bool) -> Result<OverlayStatus, String> {
    let state = app.state::<OverlayState>();
    let mut status = state.set_locked(locked);

    if locked {
        hide_settings_window(app);
    } else if !status.is_visible {
        // Unlocking explicitly via hotkey or tray should always reveal Edit Mode.
        status = state.set_visible(true);
    }

    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        window
            .set_ignore_cursor_events(locked)
            .map_err(|e| format!("failed to set ignore_cursor_events: {e}"))?;
        if !locked && status.is_visible {
            let _ = window.set_always_on_top(true);
            let _ = window.show();
            let _ = window.set_focus();
        }
    }

    sync_tray_labels(app, &status);
    emit_to_active_windows(app, EVENT_MODE_CHANGED, &status);
    Ok(status)
}

/// Toggles between Locked (click-through) and Unlocked (Edit Mode).
pub fn toggle_lock_mode(app: &AppHandle) -> Result<OverlayStatus, String> {
    let next_locked = !app.state::<OverlayState>().snapshot().is_locked;
    apply_lock_state(app, next_locked)
}

/// Shows or hides the overlay window and broadcasts the updated state.
pub fn toggle_visibility(app: &AppHandle) -> Result<OverlayStatus, String> {
    let status = app.state::<OverlayState>().toggle_visible();

    if !status.is_visible {
        hide_settings_window(app);
    }

    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        if status.is_visible {
            window
                .show()
                .map_err(|e| format!("failed to show window: {e}"))?;
            let _ = window.set_ignore_cursor_events(status.is_locked);
        } else {
            window
                .hide()
                .map_err(|e| format!("failed to hide window: {e}"))?;
        }
    }

    sync_tray_labels(app, &status);
    emit_to_active_windows(app, EVENT_MODE_CHANGED, &status);
    Ok(status)
}

/// Shows the overlay, unlocks click-through, and opens the detached Settings window.
pub async fn open_settings(app: &AppHandle) -> Result<OverlayStatus, String> {
    let state = app.state::<OverlayState>();
    state.set_visible(true);
    let status = apply_lock_state(app, false)?;
    show_settings_window(app, "settings").await?;
    Ok(status)
}

/// Synchronizes dynamic System Tray menu item labels with the current overlay state.
pub fn sync_tray_labels(app: &AppHandle, status: &OverlayStatus) {
    if let Some(handles) = app.try_state::<TrayHandles>() {
        let lock_label = if status.is_locked {
            "Unlock Overlay (Edit Mode)"
        } else {
            "Lock Overlay (Click-Through)"
        };
        let visibility_label = if status.is_visible {
            "Hide Overlay"
        } else {
            "Show Overlay"
        };
        let _ = handles.toggle_lock.set_text(lock_label);
        let _ = handles.toggle_visibility.set_text(visibility_label);
    }
}

#[tauri::command]
pub fn get_overlay_status(state: tauri::State<'_, OverlayState>) -> OverlayStatus {
    state.snapshot()
}

#[tauri::command]
pub fn set_locked(app: AppHandle, locked: bool) -> Result<OverlayStatus, String> {
    apply_lock_state(&app, locked)
}

#[tauri::command]
pub fn toggle_locked(app: AppHandle) -> Result<OverlayStatus, String> {
    toggle_lock_mode(&app)
}

#[tauri::command]
pub fn hide_overlay(app: AppHandle) -> Result<OverlayStatus, String> {
    hide_settings_window(&app);
    let status = app.state::<OverlayState>().set_visible(false);
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        window
            .hide()
            .map_err(|e| format!("failed to hide window: {e}"))?;
    }
    sync_tray_labels(&app, &status);
    emit_to_active_windows(&app, EVENT_MODE_CHANGED, &status);
    Ok(status)
}

#[tauri::command]
pub fn update_global_shortcut(app: AppHandle, shortcut_str: String) -> OverlayStatus {
    let status = shortcut::register_toggle_shortcut(&app, &shortcut_str);
    emit_to_active_windows(&app, EVENT_MODE_CHANGED, &status);
    status
}

#[tauri::command]
pub async fn toggle_settings_window(app: AppHandle, tab: Option<String>) -> Result<bool, String> {
    let requested_tab = tab.unwrap_or_else(|| "settings".to_string());
    if let Some(win) = app.get_webview_window(SETTINGS_WINDOW_LABEL) {
        let is_visible = win.is_visible().unwrap_or(false);
        let current_tab = lock_or_recover(&ACTIVE_SETTINGS_TAB)
            .clone()
            .unwrap_or_else(|| "settings".to_string());

        if is_visible && current_tab == requested_tab {
            hide_settings_window(&app);
            return Ok(false);
        }
    }

    show_settings_window(&app, &requested_tab).await?;
    Ok(true)
}

#[tauri::command]
pub fn close_settings_window(app: AppHandle) {
    hide_settings_window(&app);
}

#[tauri::command]
pub fn get_settings_tab() -> String {
    lock_or_recover(&ACTIVE_SETTINGS_TAB)
        .clone()
        .unwrap_or_else(|| "settings".to_string())
}

#[tauri::command]
pub fn set_settings_tab(tab: String) {
    *lock_or_recover(&ACTIVE_SETTINGS_TAB) = Some(tab);
}

#[tauri::command]
pub fn reposition_settings_window(app: AppHandle) {
    if let Some(win) = app.get_webview_window(SETTINGS_WINDOW_LABEL) {
        if win.is_visible().unwrap_or(false) {
            position_settings_relative_to_main(&app, &win);
        }
    }
}

#[tauri::command]
pub fn apply_dock_mode(
    app: AppHandle,
    mode: String,
    align: Option<String>,
    width_logical: Option<f64>,
) -> Result<(), String> {
    let Some(main_win) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return Ok(());
    };

    if mode == "taskbar" {
        let scale = main_win.scale_factor().unwrap_or(1.0);
        let (monitor_rect, work_area) = main_win
            .current_monitor()
            .ok()
            .flatten()
            .map(|m| {
                let mp = m.position();
                let ms = m.size();
                let wa = m.work_area();
                (
                    MonitorRect {
                        x: mp.x,
                        y: mp.y,
                        width: ms.width,
                        height: ms.height,
                    },
                    MonitorRect {
                        x: wa.position.x,
                        y: wa.position.y,
                        width: wa.size.width,
                        height: wa.size.height,
                    },
                )
            })
            .unwrap_or((
                MonitorRect {
                    x: 0,
                    y: 0,
                    width: 1920,
                    height: 1080,
                },
                MonitorRect {
                    x: 0,
                    y: 0,
                    width: 1920,
                    height: 1032,
                },
            ));

        let strip_w = (width_logical.unwrap_or(480.0).clamp(280.0, 960.0) * scale).round() as u32;
        let fallback_h = (44.0 * scale).round() as u32;
        let min_w = (280.0 * scale).round() as u32;
        let min_h = (36.0 * scale).round() as u32;
        let rect = compute_taskbar_dock_rect(
            monitor_rect,
            work_area,
            align.as_deref().unwrap_or("center"),
            strip_w,
            fallback_h,
            min_w,
            min_h,
        );
        let _ = main_win.set_size(PhysicalSize::new(rect.width, rect.height));
        let _ = main_win.set_position(PhysicalPosition::new(rect.x, rect.y));
        let _ = main_win.set_always_on_top(true);
        reposition_settings_window(app);
        return Ok(());
    }

    // Restore saved floating bounds when returning to "floating" mode.
    if let Ok(store) = app.store(SETTINGS_STORE_FILE) {
        if let Some(bounds_val) = store.get("windowBounds") {
            if let Ok(bounds) = serde_json::from_value::<SavedWindowBounds>(bounds_val) {
                let monitors = collect_monitor_rects(&main_win);
                if bounds_fit_monitors(bounds.x, bounds.y, bounds.width, bounds.height, &monitors) {
                    let _ = main_win.set_size(PhysicalSize::new(bounds.width, bounds.height));
                    let _ = main_win.set_position(PhysicalPosition::new(bounds.x, bounds.y));
                    reposition_settings_window(app);
                    return Ok(());
                }
            }
        }
    }

    let scale = main_win.scale_factor().unwrap_or(1.0);
    let _ = main_win.set_size(PhysicalSize::new(
        (720.0 * scale).round() as u32,
        (200.0 * scale).round() as u32,
    ));
    let _ = main_win.center();
    reposition_settings_window(app);
    Ok(())
}

#[tauri::command]
pub fn apply_window_bounds(
    app: AppHandle,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> Result<(), String> {
    let Some(main_win) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return Ok(());
    };
    let monitors = collect_monitor_rects(&main_win);
    if bounds_fit_monitors(x, y, width, height, &monitors) {
        let _ = main_win.set_size(PhysicalSize::new(width, height));
        let _ = main_win.set_position(PhysicalPosition::new(x, y));
    }
    Ok(())
}

#[tauri::command]
pub fn get_main_window_bounds(app: AppHandle) -> Option<SavedWindowBounds> {
    let main_win = app.get_webview_window(MAIN_WINDOW_LABEL)?;
    let pos = main_win.outer_position().ok()?;
    let size = main_win.outer_size().ok()?;
    Some(SavedWindowBounds {
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
    })
}
