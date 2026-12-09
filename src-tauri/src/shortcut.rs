use std::str::FromStr;

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::{
    state::{OverlayState, OverlayStatus},
    window,
};

/// Parses a shortcut accelerator string (e.g. `"CommandOrControl+Shift+L"`).
pub fn parse_shortcut(accelerator: &str) -> Result<Shortcut, String> {
    let trimmed = accelerator.trim();
    if trimmed.is_empty() {
        return Err("Shortcut cannot be empty".to_string());
    }
    Shortcut::from_str(trimmed).map_err(|e| format!("Invalid shortcut '{trimmed}': {e}"))
}

/// Unregisters any existing shortcuts and attempts to register `accelerator` to toggle
/// Locked / Unlocked mode. Registration failures are captured gracefully in `OverlayState`
/// so the application continues running via the System Tray.
pub fn register_toggle_shortcut(app: &AppHandle, accelerator: &str) -> OverlayStatus {
    let state = app.state::<OverlayState>();
    let _ = app.global_shortcut().unregister_all();

    let shortcut = match parse_shortcut(accelerator) {
        Ok(s) => s,
        Err(err) => {
            return state.set_shortcut_status(accelerator.to_string(), false, Some(err));
        }
    };

    let register_result = app.global_shortcut().on_shortcut(shortcut, |app, _sc, event| {
        if event.state() == ShortcutState::Pressed {
            let _ = window::toggle_lock_mode(app);
        }
    });

    match register_result {
        Ok(()) => state.set_shortcut_status(accelerator.trim().to_string(), true, None),
        Err(err) => state.set_shortcut_status(
            accelerator.trim().to_string(),
            false,
            Some(format!(
                "Could not register '{accelerator}' ({err}). Use the System Tray to toggle modes."
            )),
        ),
    }
}

/// Unregisters all global shortcuts cleanly on application exit.
pub fn unregister_all(app: &AppHandle) {
    let _ = app.global_shortcut().unregister_all();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_shortcut() {
        assert!(parse_shortcut("CommandOrControl+Shift+L").is_ok());
    }

    #[test]
    fn rejects_empty_or_invalid_shortcut() {
        assert!(parse_shortcut("").is_err());
        assert!(parse_shortcut("NotARealKey+12345").is_err());
    }
}
