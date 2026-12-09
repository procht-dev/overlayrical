use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};
use tauri_plugin_store::StoreExt;

use crate::{
    shortcut,
    state::{
        OverlayState, OverlayStatus, DEFAULT_SHORTCUT, EVENT_MODE_CHANGED, EVENT_OPEN_SETTINGS,
    },
    tray::TrayHandles,
};

const SETTINGS_STORE_FILE: &str = "settings.json";

#[derive(Debug, Clone, Deserialize)]
struct SavedWindowBounds {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Validates that saved bounds have reasonable dimensions and their center point
/// falls inside at least one connected monitor so the overlay never opens off-screen.
pub fn bounds_fit_monitors(bounds_x: i32, bounds_y: i32, width: u32, height: u32, monitors: &[MonitorRect]) -> bool {
    if width < 320 || height < 100 {
        return false;
    }
    if monitors.is_empty() {
        return true;
    }
    let cx = bounds_x as i64 + (width as i64 / 2);
    let cy = bounds_y as i64 + (height as i64 / 2);

    monitors.iter().any(|m| {
        let mx0 = m.x as i64;
        let my0 = m.y as i64;
        let mx1 = mx0 + m.width as i64;
        let my1 = my0 + m.height as i64;
        cx >= mx0 && cx < mx1 && cy >= my0 && cy < my1
    })
}

/// Restores saved `windowBounds` and `shortcut` from `settings.json` if present.
/// Returns the shortcut string to register (falling back to `DEFAULT_SHORTCUT`).
pub fn restore_saved_settings(app: &AppHandle) -> String {
    let Ok(store) = app.store(SETTINGS_STORE_FILE) else {
        return DEFAULT_SHORTCUT.to_string();
    };

    if let Some(bounds_val) = store.get("windowBounds") {
        if let Ok(bounds) = serde_json::from_value::<SavedWindowBounds>(bounds_val) {
            if let Some(window) = app.get_webview_window("main") {
                let monitors: Vec<MonitorRect> = window
                    .available_monitors()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|m| {
                        let pos = m.position();
                        let size = m.size();
                        MonitorRect {
                            x: pos.x,
                            y: pos.y,
                            width: size.width,
                            height: size.height,
                        }
                    })
                    .collect();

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

/// Applies the lock state to the main overlay window (`set_ignore_cursor_events`),
/// updates the tray menu label, and broadcasts `overlay://mode-changed`.
pub fn apply_lock_state(app: &AppHandle, locked: bool) -> Result<OverlayStatus, String> {
    let status = app.state::<OverlayState>().set_locked(locked);

    if let Some(window) = app.get_webview_window("main") {
        window
            .set_ignore_cursor_events(locked)
            .map_err(|e| format!("failed to set ignore_cursor_events: {e}"))?;
        if !locked && status.is_visible {
            let _ = window.show();
            let _ = window.set_focus();
        }
    }

    sync_tray_labels(app, &status);
    let _ = app.emit(EVENT_MODE_CHANGED, &status);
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

    if let Some(window) = app.get_webview_window("main") {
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
    let _ = app.emit(EVENT_MODE_CHANGED, &status);
    Ok(status)
}

/// Shows the overlay, unlocks click-through, focuses the window, and opens Settings.
pub fn open_settings(app: &AppHandle) -> Result<OverlayStatus, String> {
    let state = app.state::<OverlayState>();
    state.set_visible(true);
    let status = apply_lock_state(app, false)?;
    let _ = app.emit(EVENT_OPEN_SETTINGS, ());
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
    let status = app.state::<OverlayState>().set_visible(false);
    if let Some(window) = app.get_webview_window("main") {
        window
            .hide()
            .map_err(|e| format!("failed to hide window: {e}"))?;
    }
    sync_tray_labels(&app, &status);
    let _ = app.emit(EVENT_MODE_CHANGED, &status);
    Ok(status)
}

#[tauri::command]
pub fn update_global_shortcut(app: AppHandle, shortcut_str: String) -> OverlayStatus {
    let status = shortcut::register_toggle_shortcut(&app, &shortcut_str);
    let _ = app.emit(EVENT_MODE_CHANGED, &status);
    status
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_bounds_inside_monitor_and_rejects_offscreen() {
        let monitors = vec![MonitorRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }];
        assert!(bounds_fit_monitors(200, 200, 720, 200, &monitors));
        assert!(!bounds_fit_monitors(3000, 200, 720, 200, &monitors));
        assert!(!bounds_fit_monitors(200, 200, 100, 50, &monitors));
    }
}
