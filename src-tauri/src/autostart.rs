use std::path::Path;

use tauri::AppHandle;

#[cfg(target_os = "windows")]
const RUN_VALUE_NAME: &str = "Overlayrical";
#[cfg(target_os = "windows")]
const AUTO_START_INITIALIZED_KEY: &str = "autoStartInitialized";

/// Formats an executable path as a quoted Windows Registry `Run` command value,
/// stripping any verbatim `\\?\` prefix so Windows shell startup executes it reliably.
pub fn format_run_value(exe_path: &Path) -> String {
    let raw = exe_path.to_string_lossy();
    let cleaned = raw
        .strip_prefix("\\\\?\\")
        .unwrap_or(&raw)
        .trim()
        .replace('"', "");
    format!("\"{cleaned}\"")
}

/// Returns true when a stored `Run` value contains a non-empty launch command.
pub fn is_run_value_enabled(raw_value: &str) -> bool {
    let trimmed = raw_value.trim().trim_matches('"').trim();
    !trimmed.is_empty()
}

/// Returns true when running directly out of a Cargo build directory (`target\debug` or
/// `target\release`) so local dev runs and smoke tests never register build-tree binaries
/// in Windows startup or consume the user's first-run initialization flag.
pub fn is_cargo_build_artifact_path(exe_path: &Path) -> bool {
    let normalized = exe_path
        .to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase();
    normalized.contains("\\target\\debug\\") || normalized.contains("\\target\\release\\")
}

/// Decides whether first-run auto-start initialization should register Overlayrical on
/// Windows startup (defaulting to On once, never overriding a user who turned it Off).
pub fn should_apply_default_auto_start(already_initialized: bool, exe_path: &Path) -> bool {
    !already_initialized && !is_cargo_build_artifact_path(exe_path)
}

/// Enables Windows startup once on first launch of an installed build, persisting
/// `autoStartInitialized` in `settings.json` so manually turning it Off persists forever.
pub fn ensure_default_enabled(app: &AppHandle) {
    #[cfg(target_os = "windows")]
    {
        use tauri_plugin_store::StoreExt;

        use crate::state::SETTINGS_STORE_FILE;

        let Ok(store) = app.store(SETTINGS_STORE_FILE) else {
            return;
        };
        let already_initialized = store
            .get(AUTO_START_INITIALIZED_KEY)
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let Ok(exe_path) = std::env::current_exe() else {
            return;
        };
        if !should_apply_default_auto_start(already_initialized, &exe_path) {
            return;
        }

        let enabled_now = win_impl::is_enabled().unwrap_or(false);
        if enabled_now || win_impl::set_enabled(true).is_ok() {
            store.set(AUTO_START_INITIALIZED_KEY, serde_json::Value::Bool(true));
            let _ = store.save();
        }
    }

    #[cfg(not(target_os = "windows"))]
    let _ = app;
}

/// Returns whether Overlayrical is currently registered to launch on Windows startup.
/// Reads live OS state so it reflects both Settings changes and external Task Manager changes.
#[tauri::command]
pub fn get_auto_start_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        win_impl::is_enabled().unwrap_or(false)
    }

    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Enables or disables per-user Windows startup via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
#[tauri::command]
pub fn set_auto_start_enabled(app: AppHandle, enabled: bool) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        use tauri_plugin_store::StoreExt;

        use crate::state::SETTINGS_STORE_FILE;

        win_impl::set_enabled(enabled)?;
        if let Ok(store) = app.store(SETTINGS_STORE_FILE) {
            store.set(AUTO_START_INITIALIZED_KEY, serde_json::Value::Bool(true));
            let _ = store.save();
        }
        Ok(win_impl::is_enabled().unwrap_or(enabled))
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
        if enabled {
            Err("Auto-start on launch is currently supported on Windows only.".to_string())
        } else {
            Ok(false)
        }
    }
}

#[cfg(target_os = "windows")]
mod win_impl {
    use super::{format_run_value, is_run_value_enabled, RUN_VALUE_NAME};
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
            System::Registry::{
                RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
                RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE,
                REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
            },
        },
    };

    const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

    struct RegKeyGuard(HKEY);

    impl Drop for RegKeyGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn is_enabled() -> Result<bool, String> {
        let subkey = to_wide_null(RUN_SUBKEY);
        let value_name = to_wide_null(RUN_VALUE_NAME);

        let mut raw_key = HKEY::default();
        let open_err = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                Some(0),
                KEY_QUERY_VALUE,
                &mut raw_key,
            )
        };
        if open_err == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        if open_err != ERROR_SUCCESS {
            return Err(format!(
                "Unable to open Windows Run key (code {})",
                open_err.0
            ));
        }
        let key = RegKeyGuard(raw_key);

        let mut value_type = REG_VALUE_TYPE(0);
        let mut byte_len: u32 = 0;
        let query_len_err = unsafe {
            RegQueryValueExW(
                key.0,
                PCWSTR(value_name.as_ptr()),
                None,
                Some(&mut value_type),
                None,
                Some(&mut byte_len),
            )
        };
        if query_len_err == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        if query_len_err != ERROR_SUCCESS {
            return Err(format!(
                "Unable to query Windows Run value (code {})",
                query_len_err.0
            ));
        }
        if byte_len == 0 {
            return Ok(false);
        }

        let mut buf = vec![0u8; byte_len as usize];
        let query_data_err = unsafe {
            RegQueryValueExW(
                key.0,
                PCWSTR(value_name.as_ptr()),
                None,
                Some(&mut value_type),
                Some(buf.as_mut_ptr()),
                Some(&mut byte_len),
            )
        };
        if query_data_err != ERROR_SUCCESS {
            return Err(format!(
                "Unable to read Windows Run value (code {})",
                query_data_err.0
            ));
        }

        let u16_len = (byte_len as usize) / 2;
        let mut wide = Vec::with_capacity(u16_len);
        for &[lo, hi] in buf[..u16_len * 2].as_chunks::<2>().0 {
            wide.push(u16::from_le_bytes([lo, hi]));
        }
        while wide.last() == Some(&0) {
            wide.pop();
        }
        let decoded = String::from_utf16_lossy(&wide);
        Ok(is_run_value_enabled(&decoded))
    }

    pub fn set_enabled(enabled: bool) -> Result<(), String> {
        let subkey = to_wide_null(RUN_SUBKEY);
        let value_name = to_wide_null(RUN_VALUE_NAME);

        if enabled {
            let exe_path = std::env::current_exe()
                .map_err(|e| format!("Could not resolve Overlayrical executable path: {e}"))?;
            let command = format_run_value(&exe_path);
            let wide_cmd = to_wide_null(&command);
            let bytes: Vec<u8> = wide_cmd.iter().flat_map(|u| u.to_le_bytes()).collect();

            let mut raw_key = HKEY::default();
            let create_err = unsafe {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(subkey.as_ptr()),
                    Some(0),
                    PCWSTR::null(),
                    REG_OPTION_NON_VOLATILE,
                    KEY_SET_VALUE,
                    None,
                    &mut raw_key,
                    None,
                )
            };
            if create_err != ERROR_SUCCESS {
                return Err(format!(
                    "Unable to open Windows Run key for writing (code {})",
                    create_err.0
                ));
            }
            let key = RegKeyGuard(raw_key);

            let set_err = unsafe {
                RegSetValueExW(
                    key.0,
                    PCWSTR(value_name.as_ptr()),
                    Some(0),
                    REG_SZ,
                    Some(&bytes),
                )
            };
            if set_err != ERROR_SUCCESS {
                return Err(format!(
                    "Unable to save Windows startup entry (code {})",
                    set_err.0
                ));
            }
            Ok(())
        } else {
            let mut raw_key = HKEY::default();
            let open_err = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(subkey.as_ptr()),
                    Some(0),
                    KEY_SET_VALUE,
                    &mut raw_key,
                )
            };
            if open_err == ERROR_FILE_NOT_FOUND {
                return Ok(());
            }
            if open_err != ERROR_SUCCESS {
                return Err(format!(
                    "Unable to open Windows Run key (code {})",
                    open_err.0
                ));
            }
            let key = RegKeyGuard(raw_key);

            let del_err = unsafe { RegDeleteValueW(key.0, PCWSTR(value_name.as_ptr())) };
            if del_err != ERROR_SUCCESS && del_err != ERROR_FILE_NOT_FOUND {
                return Err(format!(
                    "Unable to remove Windows startup entry (code {})",
                    del_err.0
                ));
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn quotes_standard_windows_exe_path_with_spaces() {
        let path = PathBuf::from(r"C:\Program Files\Overlayrical\overlayrical.exe");
        assert_eq!(
            format_run_value(&path),
            r#""C:\Program Files\Overlayrical\overlayrical.exe""#
        );
    }

    #[test]
    fn strips_verbatim_extended_length_prefix() {
        let path = PathBuf::from(r"\\?\C:\Users\Alex\Apps\overlayrical.exe");
        assert_eq!(
            format_run_value(&path),
            r#""C:\Users\Alex\Apps\overlayrical.exe""#
        );
    }

    #[test]
    fn validates_non_empty_run_values() {
        assert!(is_run_value_enabled(r#""C:\Program Files\Overlayrical\overlayrical.exe""#));
        assert!(!is_run_value_enabled(""));
        assert!(!is_run_value_enabled("   "));
        assert!(!is_run_value_enabled("\"\""));
    }

    #[test]
    fn applies_default_auto_start_only_once_for_installed_binaries() {
        let installed = PathBuf::from(r"C:\Users\Alex\AppData\Local\Overlayrical\overlayrical.exe");
        let debug_bin = PathBuf::from(r"C:\Antigravity\overlayrical\src-tauri\target\debug\overlayrical.exe");
        let release_bin = PathBuf::from(r"C:\Antigravity\overlayrical\src-tauri\target\release\overlayrical.exe");

        assert!(should_apply_default_auto_start(false, &installed));
        assert!(!should_apply_default_auto_start(true, &installed));
        assert!(!should_apply_default_auto_start(false, &debug_bin));
        assert!(!should_apply_default_auto_start(false, &release_bin));
    }
}
