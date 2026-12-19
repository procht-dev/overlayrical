pub mod geometry;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_store::StoreExt;

pub use self::geometry::{
    bounds_fit_monitors, collect_monitor_rects, compute_settings_position, MonitorRect,
    SavedWindowBounds,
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
const SETTINGS_IDLE_DESTROY_SECS: u64 = 60;

static ACTIVE_SETTINGS_TAB: Mutex<Option<String>> = Mutex::new(None);
static SETTINGS_CREATE_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
static SETTINGS_IDLE_GEN: AtomicU64 = AtomicU64::new(0);
static SETTINGS_SHOW_GEN: AtomicU64 = AtomicU64::new(0);
static SETTINGS_DESTROY_SIGNAL: Mutex<Option<tokio::sync::oneshot::Sender<()>>> = Mutex::new(None);
#[cfg(target_os = "windows")]
static TOPMOST_GENERATION: AtomicU64 = AtomicU64::new(0);

fn settings_create_lock() -> &'static tokio::sync::Mutex<()> {
    SETTINGS_CREATE_LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

fn should_destroy_idle_settings(expected_gen: u64, current_gen: u64, is_visible: bool) -> bool {
    expected_gen == current_gen && !is_visible
}

fn should_show_settings_after_build(
    expected_gen: u64,
    current_gen: u64,
    is_locked: bool,
    is_visible: bool,
) -> bool {
    expected_gen == current_gen && !is_locked && is_visible
}

/// Cancels any pending idle-destroy timer for the detached Settings WebView2.
pub fn cancel_settings_destroy() {
    SETTINGS_IDLE_GEN.fetch_add(1, Ordering::AcqRel);
}

/// Schedules destroying the hidden Settings WebView2 after `SETTINGS_IDLE_DESTROY_SECS`
/// to reclaim renderer memory (~25–35 MB) while keeping quick reopens instant.
fn schedule_settings_destroy(app: &AppHandle) {
    let gen_id = SETTINGS_IDLE_GEN.fetch_add(1, Ordering::AcqRel) + 1;
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(SETTINGS_IDLE_DESTROY_SECS)).await;
        if SETTINGS_IDLE_GEN.load(Ordering::Acquire) != gen_id {
            return;
        }

        let _guard = settings_create_lock().lock().await;
        let Some(win) = handle.get_webview_window(SETTINGS_WINDOW_LABEL) else {
            return;
        };
        if !should_destroy_idle_settings(
            gen_id,
            SETTINGS_IDLE_GEN.load(Ordering::Acquire),
            win.is_visible().unwrap_or(false),
        ) {
            return;
        }

        // Register a oneshot before invoking `destroy()` so we hold `settings_create_lock`
        // until `WindowEvent::Destroyed` confirms Tauri has removed `"settings"` from its
        // window registry (since `WebviewWindow::destroy()` enqueues destruction asynchronously).
        let (destroyed_tx, destroyed_rx) = tokio::sync::oneshot::channel::<()>();
        *lock_or_recover(&SETTINGS_DESTROY_SIGNAL) = Some(destroyed_tx);

        let (invoked_tx, invoked_rx) = tokio::sync::oneshot::channel::<bool>();
        let main_handle = handle.clone();
        let queued = handle.run_on_main_thread(move || {
            let mut did_destroy = false;
            if let Some(current_win) = main_handle.get_webview_window(SETTINGS_WINDOW_LABEL) {
                if should_destroy_idle_settings(
                    gen_id,
                    SETTINGS_IDLE_GEN.load(Ordering::Acquire),
                    current_win.is_visible().unwrap_or(false),
                ) {
                    // `destroy()` bypasses `CloseRequested`'s `api.prevent_close()`.
                    did_destroy = current_win.destroy().is_ok();
                }
            }
            let _ = invoked_tx.send(did_destroy);
        });
        if queued.is_ok() && matches!(invoked_rx.await, Ok(true)) {
            let _ = tokio::time::timeout(Duration::from_secs(2), destroyed_rx).await;
        }
        *lock_or_recover(&SETTINGS_DESTROY_SIGNAL) = None;
    });
}

/// Restores saved `windowBounds` and `shortcut` from `settings.json` if present.
/// Returns the shortcut string to register (falling back to `DEFAULT_SHORTCUT`).
pub fn restore_saved_settings(app: &AppHandle) -> String {
    let Ok(store) = app.store(SETTINGS_STORE_FILE) else {
        return DEFAULT_SHORTCUT.to_string();
    };

    if let Some(bounds_val) = store.get("windowBounds") {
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
        win.on_window_event(move |event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = win_clone.hide();
                let _ = app_for_close.emit_to(SETTINGS_WINDOW_LABEL, EVENT_SETTINGS_VISIBILITY, false);
                schedule_settings_destroy(&app_for_close);
            }
            WindowEvent::Destroyed => {
                if let Some(tx) = lock_or_recover(&SETTINGS_DESTROY_SIGNAL).take() {
                    let _ = tx.send(());
                }
            }
            _ => {}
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
    // Always invalidate any in-flight cold `show_settings_window` build, even if the
    // Settings window does not exist yet or is still hidden.
    SETTINGS_SHOW_GEN.fetch_add(1, Ordering::AcqRel);
    if let Some(win) = app.get_webview_window(SETTINGS_WINDOW_LABEL) {
        if !win.is_visible().unwrap_or(false) {
            return;
        }
        let _ = win.hide();
        let _ = app.emit_to(SETTINGS_WINDOW_LABEL, EVENT_SETTINGS_VISIBILITY, false);
        schedule_settings_destroy(app);
    }
}

/// Opens (or focuses) the detached Settings window on the requested tab (`"settings"` | `"apps"` | `"lyrics"`),
/// positioned reactively relative to the main lyrics overlay inside the monitor work area.
/// Returns `Ok(true)` if shown, or `Ok(false)` if superseded by Lock/Hide during a cold build.
pub async fn show_settings_window(app: &AppHandle, tab: &str) -> Result<bool, String> {
    let show_gen = SETTINGS_SHOW_GEN.fetch_add(1, Ordering::AcqRel) + 1;
    cancel_settings_destroy();
    // Store requested tab BEFORE lazily creating the window so initial `get_settings_tab`
    // sees the right tab with zero first-open race.
    *lock_or_recover(&ACTIVE_SETTINGS_TAB) = Some(tab.to_string());

    let win = ensure_settings_window(app).await?;
    let status = app.state::<OverlayState>().snapshot();
    if !should_show_settings_after_build(
        show_gen,
        SETTINGS_SHOW_GEN.load(Ordering::Acquire),
        status.is_locked,
        status.is_visible,
    ) {
        if !win.is_visible().unwrap_or(false) {
            schedule_settings_destroy(app);
        }
        return Ok(false);
    }

    cancel_settings_destroy();
    position_settings_relative_to_main(app, &win);
    let _ = win.unminimize();
    let _ = win.set_always_on_top(true);
    let _ = win.show();
    let _ = win.set_focus();

    let _ = app.emit_to(SETTINGS_WINDOW_LABEL, EVENT_SETTINGS_VISIBILITY, true);
    let _ = app.emit_to(SETTINGS_WINDOW_LABEL, EVENT_SETTINGS_TAB, tab);
    Ok(true)
}

/// Applies the lock state to the main overlay window (`set_ignore_cursor_events`),
/// updates the tray menu label, auto-hides the detached settings panel when locking,
/// and broadcasts `overlay://mode-changed`.
pub fn apply_lock_state(app: &AppHandle, locked: bool) -> Result<OverlayStatus, String> {
    let state = app.state::<OverlayState>();
    let mut status = state.set_locked(locked);

    if locked {
        hide_settings_window(app);
    } else {
        cancel_topmost_reassert();
        if !status.is_visible {
            // Unlocking explicitly via hotkey or tray should always reveal Edit Mode.
            status = state.set_visible(true);
        }
    }

    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        window
            .set_ignore_cursor_events(locked)
            .map_err(|e| format!("failed to set ignore_cursor_events: {e}"))?;
        if !locked && status.is_visible {
            let _ = window.unminimize();
            let _ = window.set_always_on_top(true);
            let _ = window.show();
            let _ = window.set_focus();
        }
    }

    sync_tray_labels(app, &status);
    emit_to_active_windows(app, EVENT_MODE_CHANGED, &status);
    if locked && status.is_visible {
        crate::foreground::refresh_current_foreground();
        schedule_topmost_reassert(app);
    }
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
        cancel_topmost_reassert();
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

    if status.is_visible && status.is_locked {
        schedule_topmost_reassert(app);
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
    cancel_topmost_reassert();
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

    show_settings_window(&app, &requested_tab).await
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

/// Cancels any pending topmost Z-order re-assertion settle timers (e.g., on unlock or hide).
pub fn cancel_topmost_reassert() {
    #[cfg(target_os = "windows")]
    {
        TOPMOST_GENERATION.fetch_add(1, Ordering::AcqRel);
    }
}

/// Schedules a non-focus-stealing two-beat Win32 `HWND_TOPMOST` re-assertion (`80ms` + `300ms`)
/// strictly while the overlay is Locked and visible.
///
/// Many borderless DX12 / REDengine / Unreal games (e.g., Cyberpunk 2077) re-assert their own
/// window above existing `WS_EX_TOPMOST` surfaces during `WM_ACTIVATE` when Alt-Tabbing back in.
/// Using a generation counter collapses rapid Alt-Tab bursts into a single settle pass with 0%
/// idle polling, and `SWP_NOACTIVATE` ensures focus is never stolen from the game.
pub fn schedule_topmost_reassert(app: &AppHandle) {
    #[cfg(target_os = "windows")]
    {
        let Some(state) = app.try_state::<OverlayState>() else {
            return;
        };
        let snap = state.snapshot();
        if !snap.is_locked || !snap.is_visible {
            return;
        }

        let gen_id = TOPMOST_GENERATION.fetch_add(1, Ordering::AcqRel) + 1;
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            for delay_ms in [80_u64, 220_u64] {
                tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                if TOPMOST_GENERATION.load(Ordering::Acquire) != gen_id {
                    return;
                }
                let Some(state) = handle.try_state::<OverlayState>() else {
                    return;
                };
                let snap = state.snapshot();
                if !snap.is_locked || !snap.is_visible {
                    return;
                }
                let main_handle = handle.clone();
                let _ = handle.run_on_main_thread(move || {
                    reassert_topmost_no_activate(&main_handle);
                });
            }
        });
    }

    #[cfg(not(target_os = "windows"))]
    let _ = app;
}

#[cfg(target_os = "windows")]
fn reassert_topmost_no_activate(app: &AppHandle) {
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
        },
    };

    let Some(main_win) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };
    let Ok(raw_hwnd) = main_win.hwnd() else {
        return;
    };
    unsafe {
        let _ = SetWindowPos(
            HWND(raw_hwnd.0),
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        );
    }
}

/// Validates that an external link uses strict `https://` before delegating to the OS browser.
pub fn validate_external_https_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return Err("Invalid URL length".to_string());
    }
    let parsed = reqwest::Url::parse(trimmed).map_err(|e| format!("Invalid URL: {e}"))?;
    if parsed.scheme() != "https" || parsed.host_str().is_none() {
        return Err("Only HTTPS external links are allowed".to_string());
    }
    Ok(parsed.to_string())
}

#[tauri::command]
pub fn open_external_url(app: AppHandle, url: String) -> Result<(), String> {
    let safe = validate_external_https_url(&url)?;
    app.opener()
        .open_url(&safe, None::<&str>)
        .map_err(|e| format!("Failed to open browser link: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_only_https_external_urls() {
        assert!(validate_external_https_url("https://lrclib.net").is_ok());
        assert!(validate_external_https_url("https://github.com/procht-dev/overlayrical").is_ok());
        assert!(validate_external_https_url("http://lrclib.net").is_err());
        assert!(validate_external_https_url("file:///C:/Windows/System32/calc.exe").is_err());
        assert!(validate_external_https_url("javascript:alert(1)").is_err());
    }

    #[test]
    fn idle_settings_destroy_guard_requires_matching_gen_and_hidden() {
        assert!(should_destroy_idle_settings(3, 3, false));
        assert!(!should_destroy_idle_settings(3, 4, false));
        assert!(!should_destroy_idle_settings(3, 3, true));
        assert!(!should_destroy_idle_settings(3, 4, true));
    }

    #[test]
    fn settings_show_guard_blocks_stale_or_locked_or_hidden_builds() {
        assert!(should_show_settings_after_build(2, 2, false, true));
        assert!(!should_show_settings_after_build(2, 3, false, true));
        assert!(!should_show_settings_after_build(2, 2, true, true));
        assert!(!should_show_settings_after_build(2, 2, false, false));
    }
}
