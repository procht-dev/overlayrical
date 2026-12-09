use serde::Serialize;
use std::sync::Mutex;

/// Default system-wide shortcut to toggle Locked (click-through) vs Unlocked (Edit Mode).
pub const DEFAULT_SHORTCUT: &str = "CommandOrControl+Shift+L";

/// Tauri event emitted whenever overlay lock, visibility, or shortcut state changes.
pub const EVENT_MODE_CHANGED: &str = "overlay://mode-changed";

/// Tauri event emitted when the user opens Settings from the System Tray.
pub const EVENT_OPEN_SETTINGS: &str = "overlay://open-settings";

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
        self.inner
            .lock()
            .expect("overlay state mutex poisoned")
            .clone()
    }

    /// Updates lock state and returns the updated snapshot.
    pub fn set_locked(&self, locked: bool) -> OverlayStatus {
        let mut guard = self.inner.lock().expect("overlay state mutex poisoned");
        guard.is_locked = locked;
        guard.clone()
    }

    /// Toggles lock state and returns the updated snapshot.
    #[cfg(test)]
    pub fn toggle_locked(&self) -> OverlayStatus {
        let mut guard = self.inner.lock().expect("overlay state mutex poisoned");
        guard.is_locked = !guard.is_locked;
        guard.clone()
    }

    /// Updates visibility state and returns the updated snapshot.
    pub fn set_visible(&self, visible: bool) -> OverlayStatus {
        let mut guard = self.inner.lock().expect("overlay state mutex poisoned");
        guard.is_visible = visible;
        guard.clone()
    }

    /// Toggles visibility state and returns the updated snapshot.
    pub fn toggle_visible(&self) -> OverlayStatus {
        let mut guard = self.inner.lock().expect("overlay state mutex poisoned");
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
        let mut guard = self.inner.lock().expect("overlay state mutex poisoned");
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
}
