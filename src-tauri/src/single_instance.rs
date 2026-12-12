use std::sync::Mutex;

use tauri::{AppHandle, Manager};

use crate::state::lock_or_recover;
#[cfg(target_os = "windows")]
use crate::window;

/// Managed single-instance guard ensuring only one Overlayrical process runs per user session.
///
/// On Windows, uses a session-scoped Kernel Named Mutex (`Local\com.overlayrical.app.single-instance`)
/// paired with an auto-reset Named Event (`Local\com.overlayrical.app.wakeup`):
/// - The kernel automatically destroys the mutex if the owning process exits or crashes (no stale lockfiles).
/// - If a second launch is attempted, it signals the existing instance's wakeup event and exits
///   immediately before initializing WebView2, tray icons, or global hotkeys.
/// - The primary instance blocks in `WaitForSingleObject` (0% idle CPU) and reveals Edit Mode on wakeup.
pub struct SingleInstanceGuard {
    inner: Mutex<Option<PlatformGuard>>,
}

impl SingleInstanceGuard {
    fn new(guard: PlatformGuard) -> Self {
        Self {
            inner: Mutex::new(Some(guard)),
        }
    }

    pub fn shutdown(&self) {
        let taken = lock_or_recover(&self.inner).take();
        drop(taken);
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Attempts to claim the single-instance lock for Overlayrical.
/// Returns `Some(SingleInstanceGuard)` for the primary process, or `None` if another instance
/// is already running (after signaling the running instance to reveal itself).
pub fn acquire() -> Option<SingleInstanceGuard> {
    #[cfg(target_os = "windows")]
    {
        win_impl::acquire_named(
            win_impl::APP_MUTEX_NAME,
            win_impl::APP_WAKEUP_EVENT_NAME,
        )
        .map(SingleInstanceGuard::new)
    }

    #[cfg(not(target_os = "windows"))]
    {
        Some(SingleInstanceGuard::new(PlatformGuard))
    }
}

/// Starts the zero-idle-CPU background listener that reveals the running overlay in Edit Mode
/// whenever the user launches a duplicate Overlayrical process.
pub fn start_wakeup_listener(app: &AppHandle) {
    #[cfg(target_os = "windows")]
    {
        let state = app.state::<SingleInstanceGuard>();
        let mut guard = lock_or_recover(&state.inner);
        if let Some(ref mut platform) = *guard {
            let handle = app.clone();
            platform.start_listener(move || {
                let app_main = handle.clone();
                let _ = handle.run_on_main_thread(move || {
                    let _ = window::apply_lock_state(&app_main, false);
                });
            });
        }
    }

    #[cfg(not(target_os = "windows"))]
    let _ = app;
}

/// Deterministically stops the wakeup listener thread and closes kernel handles on app exit.
pub fn shutdown(app: &AppHandle) {
    if let Some(state) = app.try_state::<SingleInstanceGuard>() {
        state.shutdown();
    }
}

#[cfg(not(target_os = "windows"))]
struct PlatformGuard;

#[cfg(target_os = "windows")]
use win_impl::PlatformGuard;

#[cfg(target_os = "windows")]
mod win_impl {
    use std::ffi::c_void;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0},
            System::Threading::{
                CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject,
                EVENT_MODIFY_STATE, INFINITE,
            },
        },
    };

    pub const APP_MUTEX_NAME: &str = "Local\\com.overlayrical.app.single-instance";
    pub const APP_WAKEUP_EVENT_NAME: &str = "Local\\com.overlayrical.app.wakeup";

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub struct PlatformGuard {
        mutex_raw: isize,
        event_raw: isize,
        stop_flag: Arc<AtomicBool>,
        listener_thread: Option<JoinHandle<()>>,
    }

    impl PlatformGuard {
        pub fn start_listener<F>(&mut self, on_wakeup: F)
        where
            F: Fn() + Send + 'static,
        {
            if self.event_raw == 0 || self.listener_thread.is_some() {
                return;
            }
            let event_raw = self.event_raw;
            let stop = Arc::clone(&self.stop_flag);

            let join = thread::Builder::new()
                .name("single-instance-listener".to_string())
                .spawn(move || {
                    let event_handle = HANDLE(event_raw as *mut c_void);
                    loop {
                        let wait = unsafe { WaitForSingleObject(event_handle, INFINITE) };
                        if stop.load(Ordering::Acquire) || wait != WAIT_OBJECT_0 {
                            break;
                        }
                        on_wakeup();
                    }
                })
                .ok();

            self.listener_thread = join;
        }
    }

    impl Drop for PlatformGuard {
        fn drop(&mut self) {
            self.stop_flag.store(true, Ordering::Release);
            if self.event_raw != 0 {
                let event_handle = HANDLE(self.event_raw as *mut c_void);
                unsafe {
                    let _ = SetEvent(event_handle);
                }
            }
            // Join listener BEFORE closing the event handle so WaitForSingleObject never sees a closed handle.
            if let Some(join) = self.listener_thread.take() {
                let _ = join.join();
            }
            unsafe {
                if self.event_raw != 0 {
                    let _ = CloseHandle(HANDLE(self.event_raw as *mut c_void));
                    self.event_raw = 0;
                }
                if self.mutex_raw != 0 {
                    let _ = CloseHandle(HANDLE(self.mutex_raw as *mut c_void));
                    self.mutex_raw = 0;
                }
            }
        }
    }

    fn signal_wakeup_event(event_name: &str) {
        let wide = to_wide_null(event_name);
        for attempt in 0..2 {
            unsafe {
                if let Ok(evt) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(wide.as_ptr())) {
                    let _ = SetEvent(evt);
                    let _ = CloseHandle(evt);
                    return;
                }
            }
            if attempt == 0 {
                // Handle tiny startup race if user double-clicked within milliseconds of launch.
                thread::sleep(Duration::from_millis(50));
            }
        }
    }

    pub fn acquire_named(mutex_name: &str, event_name: &str) -> Option<PlatformGuard> {
        let mutex_wide = to_wide_null(mutex_name);
        let event_wide = to_wide_null(event_name);

        unsafe {
            let Ok(mutex_handle) = CreateMutexW(None, false, PCWSTR(mutex_wide.as_ptr())) else {
                // If the OS fails unexpectedly to create a named mutex, fail open rather than bricking launch.
                return Some(PlatformGuard {
                    mutex_raw: 0,
                    event_raw: 0,
                    stop_flag: Arc::new(AtomicBool::new(false)),
                    listener_thread: None,
                });
            };

            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(mutex_handle);
                signal_wakeup_event(event_name);
                return None;
            }

            let event_raw = CreateEventW(None, false, false, PCWSTR(event_wide.as_ptr()))
                .map(|h| h.0 as isize)
                .unwrap_or(0);

            Some(PlatformGuard {
                mutex_raw: mutex_handle.0 as isize,
                event_raw,
                stop_flag: Arc::new(AtomicBool::new(false)),
                listener_thread: None,
            })
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::sync::atomic::AtomicUsize;
        use std::time::{SystemTime, UNIX_EPOCH};

        fn unique_names(tag: &str) -> (String, String) {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let pid = std::process::id();
            (
                format!("Local\\com.overlayrical.test.{tag}.mutex.{pid}.{nanos}"),
                format!("Local\\com.overlayrical.test.{tag}.event.{pid}.{nanos}"),
            )
        }

        #[test]
        fn blocks_second_instance_and_releases_on_drop() {
            let (mutex_name, event_name) = unique_names("block");

            let primary = acquire_named(&mutex_name, &event_name);
            assert!(primary.is_some(), "first instance should acquire lock");

            let duplicate = acquire_named(&mutex_name, &event_name);
            assert!(
                duplicate.is_none(),
                "second instance must be blocked while primary holds lock"
            );

            drop(primary);

            let relaunched = acquire_named(&mutex_name, &event_name);
            assert!(
                relaunched.is_some(),
                "relaunching after primary exits should succeed immediately"
            );
        }

        #[test]
        fn duplicate_launch_wakes_primary_listener_callback() {
            let (mutex_name, event_name) = unique_names("wakeup");

            let mut primary = acquire_named(&mutex_name, &event_name).expect("primary acquire");
            let hits = Arc::new(AtomicUsize::new(0));
            let hits_clone = Arc::clone(&hits);

            primary.start_listener(move || {
                hits_clone.fetch_add(1, Ordering::SeqCst);
            });

            // Simulate launching two duplicate instances while primary is running.
            assert!(acquire_named(&mutex_name, &event_name).is_none());
            thread::sleep(Duration::from_millis(40));
            assert!(acquire_named(&mutex_name, &event_name).is_none());

            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            while hits.load(Ordering::SeqCst) < 2 && std::time::Instant::now() < deadline {
                thread::sleep(Duration::from_millis(10));
            }

            assert_eq!(hits.load(Ordering::SeqCst), 2);
            drop(primary);
        }
    }
}
