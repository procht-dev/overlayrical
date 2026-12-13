use serde::Serialize;
use std::sync::{Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard};
use tauri::{AppHandle, Emitter, Manager};

/// Default system-wide shortcut to toggle Locked (click-through) vs Unlocked (Edit Mode).
pub const DEFAULT_SHORTCUT: &str = "CommandOrControl+Shift+L";

/// Shared Tauri store filename used for persisted app settings & auth tokens.
pub const SETTINGS_STORE_FILE: &str = "settings.json";

/// Main transparent lyrics overlay window label.
pub const MAIN_WINDOW_LABEL: &str = "main";

/// Detached settings/apps/lyrics panel window label.
pub const SETTINGS_WINDOW_LABEL: &str = "settings";

/// Tauri event emitted whenever overlay lock, visibility, or shortcut state changes.
pub const EVENT_MODE_CHANGED: &str = "overlay://mode-changed";

/// Tauri event emitted when the detached settings window should switch active tab (`"settings"` | `"apps"` | `"lyrics"`).
pub const EVENT_SETTINGS_TAB: &str = "settings://select-tab";

/// Tauri event emitted when the detached settings window is shown or hidden.
pub const EVENT_SETTINGS_VISIBILITY: &str = "settings://visibility";

/// Tauri event emitted whenever in-app update availability or download progress changes.
pub const EVENT_UPDATER_STATE: &str = "updater://state-changed";

/// Locks a `Mutex`, recovering the inner value if a previous holder panicked instead of aborting.
pub fn lock_or_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Acquires a shared `RwLock` read guard, recovering if poisoned instead of aborting.
pub fn read_or_recover<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Acquires an exclusive `RwLock` write guard, recovering if poisoned instead of aborting.
pub fn write_or_recover<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    lock.write()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Returns `true` iff the detached `"settings"` webview exists and is currently visible.
pub fn is_settings_window_visible(app: &AppHandle) -> bool {
    app.get_webview_window(SETTINGS_WINDOW_LABEL)
        .is_some_and(|win| win.is_visible().unwrap_or(false))
}

/// Emits an event to `"main"` and only forwards to `"settings"` when `"settings"` is visible.
/// Avoids serializing heavy lyrics/media payloads to a hidden WebView2 instance during gaming.
pub fn emit_to_active_windows<S: Serialize>(app: &AppHandle, event: &str, payload: &S) {
    let _ = app.emit_to(MAIN_WINDOW_LABEL, event, payload);
    if is_settings_window_visible(app) {
        let _ = app.emit_to(SETTINGS_WINDOW_LABEL, event, payload);
    }
}

/// Serializable snapshot of the overlay runtime state sent to the frontend.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OverlayStatus {
    pub is_locked: bool,
    pub is_visible: bool,
    pub shortcut: String,
    pub shortcut_registered: bool,
    pub shortcut_error: Option<String>,
}

/// Thread-safe backend state for the overlay window and global shortcut.
#[derive(Debug)]
pub struct OverlayState {
    inner: Mutex<OverlayStatus>,
}

impl Default for OverlayState {
    fn default() -> Self {
        Self::new()
    }
}

impl OverlayState {
    /// Creates a new `OverlayState` defaulting to Locked (click-through) and visible.
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(OverlayStatus {
                is_locked: true,
                is_visible: true,
                shortcut: DEFAULT_SHORTCUT.to_string(),
                shortcut_registered: false,
                shortcut_error: None,
            }),
        }
    }

    /// Returns a cloned snapshot of the current status.
    pub fn snapshot(&self) -> OverlayStatus {
        lock_or_recover(&self.inner).clone()
    }

    /// Updates lock state and returns the updated snapshot.
    pub fn set_locked(&self, locked: bool) -> OverlayStatus {
        let mut guard = lock_or_recover(&self.inner);
        guard.is_locked = locked;
        guard.clone()
    }

    /// Toggles lock state and returns the updated snapshot.
    #[cfg(test)]
    pub fn toggle_locked(&self) -> OverlayStatus {
        let mut guard = lock_or_recover(&self.inner);
        guard.is_locked = !guard.is_locked;
        guard.clone()
    }

    /// Updates visibility state and returns the updated snapshot.
    pub fn set_visible(&self, visible: bool) -> OverlayStatus {
        let mut guard = lock_or_recover(&self.inner);
        guard.is_visible = visible;
        guard.clone()
    }

    /// Toggles visibility state and returns the updated snapshot.
    pub fn toggle_visible(&self) -> OverlayStatus {
        let mut guard = lock_or_recover(&self.inner);
        guard.is_visible = !guard.is_visible;
        guard.clone()
    }

    /// Updates global shortcut registration status and any user-facing conflict message.
    pub fn set_shortcut_status(
        &self,
        shortcut: String,
        registered: bool,
        error: Option<String>,
    ) -> OverlayStatus {
        let mut guard = lock_or_recover(&self.inner);
        guard.shortcut = shortcut;
        guard.shortcut_registered = registered;
        guard.shortcut_error = error;
        guard.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_locked_and_visible() {
        let state = OverlayState::new();
        let snap = state.snapshot();
        assert!(snap.is_locked);
        assert!(snap.is_visible);
        assert_eq!(snap.shortcut, DEFAULT_SHORTCUT);
        assert!(!snap.shortcut_registered);
        assert!(snap.shortcut_error.is_none());
    }

    #[test]
    fn toggle_locked_flips_state() {
        let state = OverlayState::new();
        let unlocked = state.toggle_locked();
        assert!(!unlocked.is_locked);
        let relocked = state.toggle_locked();
        assert!(relocked.is_locked);
    }

    #[test]
    fn serializes_to_camel_case_json() {
        let state = OverlayState::new();
        let snap = state.set_shortcut_status(
            "CommandOrControl+Shift+L".to_string(),
            false,
            Some("Hotkey already in use".to_string()),
        );
        let json = serde_json::to_value(&snap).expect("serialize OverlayStatus");
        assert_eq!(json["isLocked"], true);
        assert_eq!(json["isVisible"], true);
        assert_eq!(json["shortcut"], "CommandOrControl+Shift+L");
        assert_eq!(json["shortcutRegistered"], false);
        assert_eq!(json["shortcutError"], "Hotkey already in use");
    }

    #[test]
    fn lock_or_recover_survives_poisoned_mutex() {
        let mutex = std::sync::Arc::new(Mutex::new(42u32));
        let clone = std::sync::Arc::clone(&mutex);
        let _ = std::thread::spawn(move || {
            let mut guard = clone.lock().unwrap();
            *guard = 99;
            panic!("intentional poison");
        })
        .join();
        assert!(mutex.is_poisoned());
        assert_eq!(*lock_or_recover(&mutex), 99);
    }
}
