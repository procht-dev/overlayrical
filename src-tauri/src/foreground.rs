use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use tauri::AppHandle;

use crate::state::lock_or_recover;

pub const EVENT_FOREGROUND_CHANGED: &str = "window://foreground-changed";

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ForegroundApp {
    pub process_name: String,
    pub window_title: String,
}

static CURRENT_FOREGROUND: Mutex<Option<ForegroundApp>> = Mutex::new(None);
#[cfg(target_os = "windows")]
static APP_HANDLE: OnceLock<AppHandle> = OnceLock::new();

/// Classifies whether the foreground app changed process name vs only window title.
/// Returns `(process_changed, any_changed)`.
pub fn classify_foreground_change(
    prev: Option<&ForegroundApp>,
    next: &ForegroundApp,
) -> (bool, bool) {
    match prev {
        None => (true, true),
        Some(existing) if existing == next => (false, false),
        Some(existing) => (existing.process_name != next.process_name, true),
    }
}

#[cfg(target_os = "windows")]
mod win_impl {
    use std::{
        collections::BTreeSet,
        path::Path,
        sync::atomic::{AtomicU32, Ordering},
    };

    use tauri::Emitter;
    use windows::{
        core::{BOOL, PWSTR},
        Win32::{
            Foundation::{CloseHandle, HWND, LPARAM, WPARAM},
            System::Threading::{
                GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
            UI::{
                Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK},
                WindowsAndMessaging::{
                    EnumWindows, GetForegroundWindow, GetMessageW, GetWindowTextLengthW,
                    GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, PostThreadMessageW,
                    EVENT_SYSTEM_FOREGROUND, MSG, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
                    WM_QUIT,
                },
            },
        },
    };

    use super::{
        classify_foreground_change, ForegroundApp, APP_HANDLE, CURRENT_FOREGROUND,
        EVENT_FOREGROUND_CHANGED,
    };
    use crate::state::{
        is_settings_window_visible, lock_or_recover, MAIN_WINDOW_LABEL, SETTINGS_WINDOW_LABEL,
    };

    static WATCHER_THREAD_ID: AtomicU32 = AtomicU32::new(0);

    const TRANSIENT_SHELL_PROCESSES: &[&str] = &[
        "shellexperiencehost.exe",
        "startmenuexperiencehost.exe",
        "searchhost.exe",
        "textinputhost.exe",
        "lockapp.exe",
    ];

    const IGNORED_SYSTEM_PROCESSES: &[&str] = &[
        "applicationframehost.exe",
        "shellexperiencehost.exe",
        "startmenuexperiencehost.exe",
        "searchhost.exe",
        "textinputhost.exe",
        "lockapp.exe",
        "explorer.exe",
    ];

    pub fn start(app: &tauri::AppHandle) {
        if APP_HANDLE.set(app.clone()).is_err() {
            return;
        }

        let _ = std::thread::Builder::new()
            .name("foreground-watcher".to_string())
            .spawn(|| unsafe {
                WATCHER_THREAD_ID.store(GetCurrentThreadId(), Ordering::Release);

                // Capture initial foreground window cleanly.
                let initial = GetForegroundWindow();
                handle_foreground_hwnd(initial);

                let hook = SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    None,
                    Some(win_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                );

                if hook.is_invalid() {
                    WATCHER_THREAD_ID.store(0, Ordering::Release);
                    return;
                }

                // Blocking OS message loop: 0% idle CPU, wakes strictly on foreground switch.
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {}

                let _ = UnhookWinEvent(hook);
                WATCHER_THREAD_ID.store(0, Ordering::Release);
            });
    }

    pub fn stop() {
        let tid = WATCHER_THREAD_ID.swap(0, Ordering::AcqRel);
        if tid != 0 {
            unsafe {
                let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }

    unsafe extern "system" fn win_event_proc(
        _hook: HWINEVENTHOOK,
        _event: u32,
        hwnd: HWND,
        _id_object: i32,
        _id_child: i32,
        _id_thread: u32,
        _time: u32,
    ) {
        handle_foreground_hwnd(hwnd);
    }

    unsafe fn handle_foreground_hwnd(hwnd: HWND) {
        if hwnd.0.is_null() {
            return;
        }
        let own_pid = std::process::id();
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == own_pid {
            return;
        }

        let Some(process_name) = query_process_basename(pid) else {
            return;
        };
        if TRANSIENT_SHELL_PROCESSES.contains(&process_name.as_str()) {
            return;
        }

        let window_title = read_window_title(hwnd);
        let next = ForegroundApp {
            process_name,
            window_title,
        };

        let (process_changed, any_changed) = {
            let mut guard = lock_or_recover(&CURRENT_FOREGROUND);
            let flags = classify_foreground_change(guard.as_ref(), &next);
            if flags.1 {
                *guard = Some(next.clone());
            }
            flags
        };

        if any_changed {
            if let Some(app) = APP_HANDLE.get() {
                // Main overlay only uses `process_name` for blacklist/profile resolution.
                if process_changed {
                    let _ = app.emit_to(MAIN_WINDOW_LABEL, EVENT_FOREGROUND_CHANGED, &next);
                }
                // Settings window shows process + title on Apps tab; only emit when visible.
                if is_settings_window_visible(app) {
                    let _ = app.emit_to(SETTINGS_WINDOW_LABEL, EVENT_FOREGROUND_CHANGED, &next);
                }
            }
        }
    }

    unsafe fn query_process_basename(pid: u32) -> Option<String> {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 512];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(handle);

        if !ok || size == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        Path::new(&full)
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .filter(|s| !s.is_empty())
    }

    unsafe fn read_window_title(hwnd: HWND) -> String {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, &mut buf);
        if copied <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..copied as usize])
    }

    pub fn list_running_apps() -> Vec<String> {
        let mut names = BTreeSet::<String>::new();
        unsafe {
            let ptr = &mut names as *mut BTreeSet<String>;
            let _ = EnumWindows(Some(enum_window_proc), LPARAM(ptr as isize));
        }
        names.into_iter().collect()
    }

    unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) <= 0 {
            return BOOL(1);
        }
        let own_pid = std::process::id();
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == own_pid {
            return BOOL(1);
        }

        if let Some(name) = query_process_basename(pid) {
            if !IGNORED_SYSTEM_PROCESSES.contains(&name.as_str()) {
                let set = &mut *(lparam.0 as *mut BTreeSet<String>);
                set.insert(name);
            }
        }
        BOOL(1)
    }
}

pub fn start_foreground_watcher(app: &AppHandle) {
    #[cfg(target_os = "windows")]
    win_impl::start(app);

    #[cfg(not(target_os = "windows"))]
    let _ = app;
}

pub fn stop_foreground_watcher() {
    #[cfg(target_os = "windows")]
    win_impl::stop();
}

#[tauri::command]
pub fn get_foreground_app() -> Option<ForegroundApp> {
    lock_or_recover(&CURRENT_FOREGROUND).clone()
}

#[tauri::command]
pub async fn list_running_apps() -> Vec<String> {
    #[cfg(target_os = "windows")]
    {
        tokio::task::spawn_blocking(win_impl::list_running_apps)
            .await
            .unwrap_or_default()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_process_change_from_title_only_change() {
        let chrome_tab1 = ForegroundApp {
            process_name: "chrome.exe".to_string(),
            window_title: "Tab 1".to_string(),
        };
        let chrome_tab2 = ForegroundApp {
            process_name: "chrome.exe".to_string(),
            window_title: "Tab 2".to_string(),
        };
        let game = ForegroundApp {
            process_name: "valorant.exe".to_string(),
            window_title: "VALORANT".to_string(),
        };

        assert_eq!(classify_foreground_change(None, &chrome_tab1), (true, true));
        assert_eq!(
            classify_foreground_change(Some(&chrome_tab1), &chrome_tab1),
            (false, false)
        );
        assert_eq!(
            classify_foreground_change(Some(&chrome_tab1), &chrome_tab2),
            (false, true)
        );
        assert_eq!(
            classify_foreground_change(Some(&chrome_tab2), &game),
            (true, true)
        );
    }
}
