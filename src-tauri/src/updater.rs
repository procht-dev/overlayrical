use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::state::{emit_to_active_windows, lock_or_recover, EVENT_UPDATER_STATE};

#[cfg_attr(not(feature = "updater"), allow(dead_code))]
const REPO_RELEASES_TAG_BASE: &str = "https://github.com/procht-dev/overlayrical/releases/tag/v";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(not(feature = "updater"), allow(dead_code))]
pub enum UpdatePhase {
    Idle,
    Checking,
    UpToDate,
    Available,
    Downloading,
    Installing,
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatusPayload {
    pub supported: bool,
    pub status: UpdatePhase,
    pub current_version: String,
    pub available_version: Option<String>,
    pub release_notes: Option<String>,
    pub release_url: Option<String>,
    pub pub_date: Option<String>,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub progress_percent: Option<u8>,
    pub dismissed: bool,
    pub error: Option<String>,
}

impl UpdateStatusPayload {
    fn initial(supported: bool) -> Self {
        Self {
            supported,
            status: UpdatePhase::Idle,
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            available_version: None,
            release_notes: None,
            release_url: None,
            pub_date: None,
            downloaded_bytes: 0,
            total_bytes: None,
            progress_percent: None,
            dismissed: false,
            error: None,
        }
    }
}

/// Managed runtime state for in-app update checks and downloads.
pub struct UpdaterState {
    status: Mutex<UpdateStatusPayload>,
    #[cfg(feature = "updater")]
    op_lock: tokio::sync::Mutex<()>,
    #[cfg(feature = "updater")]
    pending: tokio::sync::Mutex<Option<tauri_plugin_updater::Update>>,
}

impl Default for UpdaterState {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdaterState {
    pub fn new() -> Self {
        Self {
            status: Mutex::new(UpdateStatusPayload::initial(cfg!(feature = "updater"))),
            #[cfg(feature = "updater")]
            op_lock: tokio::sync::Mutex::new(()),
            #[cfg(feature = "updater")]
            pending: tokio::sync::Mutex::new(None),
        }
    }

    pub fn snapshot(&self) -> UpdateStatusPayload {
        lock_or_recover(&self.status).clone()
    }

    fn update_and_emit<F>(&self, app: &AppHandle, mutate: F) -> UpdateStatusPayload
    where
        F: FnOnce(&mut UpdateStatusPayload),
    {
        let next = {
            let mut guard = lock_or_recover(&self.status);
            mutate(&mut guard);
            guard.clone()
        };
        emit_to_active_windows(app, EVENT_UPDATER_STATE, &next);
        next
    }
}

/// Normalizes a semver version string by removing leading whitespace and an optional `'v'` prefix.
pub fn normalize_version(version: &str) -> String {
    version.trim().trim_start_matches(['v', 'V']).to_string()
}

/// Builds the clickable GitHub Releases tag URL for a discovered update version.
#[cfg_attr(not(feature = "updater"), allow(dead_code))]
pub fn build_release_notes_url(version: &str) -> String {
    let clean = normalize_version(version);
    format!("{REPO_RELEASES_TAG_BASE}{clean}")
}

/// Returns true when the discovered version matches the user's persisted skipped version.
#[cfg_attr(not(feature = "updater"), allow(dead_code))]
pub fn is_version_skipped(available: &str, skipped: Option<&str>) -> bool {
    let Some(skip_raw) = skipped else {
        return false;
    };
    let a = normalize_version(available);
    let s = normalize_version(skip_raw);
    !a.is_empty() && !s.is_empty() && a.eq_ignore_ascii_case(&s)
}

/// Computes an integer download progress percentage clamped to `0..=100`.
#[cfg_attr(not(feature = "updater"), allow(dead_code))]
pub fn compute_download_percent(downloaded: u64, total: Option<u64>) -> Option<u8> {
    let total = total.filter(|&t| t > 0)?;
    let pct = ((downloaded.saturating_mul(100)) / total).min(100);
    Some(pct as u8)
}

/// Spawns a silent, non-blocking startup update check 12 seconds after launch
/// when `autoCheckUpdates` is enabled (On by default) and compiled with the `updater` feature.
pub fn start_background_check(app: &AppHandle) {
    #[cfg(feature = "updater")]
    {
        use std::time::Duration;
        use tauri_plugin_store::StoreExt;

        use crate::state::SETTINGS_STORE_FILE;

        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(12)).await;

            let auto_check = handle
                .store(SETTINGS_STORE_FILE)
                .ok()
                .and_then(|store| store.get("autoCheckUpdates"))
                .and_then(|v| v.as_bool())
                .unwrap_or(true);

            if !auto_check {
                return;
            }

            let _ = run_update_check(&handle, false).await;
        });
    }

    #[cfg(not(feature = "updater"))]
    let _ = app;
}

/// Triggers a manual update check from backend handlers (e.g., System Tray menu).
#[cfg(feature = "updater")]
pub fn spawn_manual_check_if_idle(app: &AppHandle) {
    let phase = app.state::<UpdaterState>().snapshot().status;
    if matches!(
        phase,
        UpdatePhase::Checking
            | UpdatePhase::Downloading
            | UpdatePhase::Installing
            | UpdatePhase::Available
    ) {
        return;
    }
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = run_update_check(&handle, true).await;
    });
}

#[cfg(feature = "updater")]
fn build_updater(
    app: &AppHandle,
) -> tauri_plugin_updater::Result<tauri_plugin_updater::Updater> {
    use tauri_plugin_updater::UpdaterExt;

    let app_exit = app.clone();
    app.updater_builder()
        .on_before_exit(move || {
            // Release our Win32 single-instance mutex ONLY after Minisign signature
            // verification and extraction succeed, right before the NSIS installer launches,
            // and chain Tauri's default `cleanup_before_exit()` so tray icons & windows clean up.
            crate::single_instance::shutdown(&app_exit);
            app_exit.cleanup_before_exit();
        })
        .build()
}

#[cfg(feature = "updater")]
async fn run_update_check(app: &AppHandle, manual: bool) -> Result<UpdateStatusPayload, String> {
    use tauri_plugin_store::StoreExt;

    use crate::{state::SETTINGS_STORE_FILE, tray};

    let state = app.state::<UpdaterState>();
    let Ok(_guard) = state.op_lock.try_lock() else {
        return Ok(state.snapshot());
    };

    if manual {
        state.update_and_emit(app, |s| {
            s.status = UpdatePhase::Checking;
            s.error = None;
        });
    }

    let skipped_version = app
        .store(SETTINGS_STORE_FILE)
        .ok()
        .and_then(|store| store.get("skippedUpdateVersion"))
        .and_then(|v| v.as_str().map(str::to_string));

    let updater = match build_updater(app) {
        Ok(u) => u,
        Err(err) => {
            let msg = format!("Updater is not configured: {err}");
            if manual {
                let snap = state.update_and_emit(app, |s| {
                    s.status = UpdatePhase::Error;
                    s.error = Some(msg.clone());
                });
                return Ok(snap);
            }
            return Err(msg);
        }
    };

    match updater.check().await {
        Ok(Some(update)) => {
            let version = normalize_version(&update.version);
            let notes = update
                .body
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let pub_date = update.date.map(|d| d.to_string());
            let release_url = build_release_notes_url(&version);
            let dismissed = !manual && is_version_skipped(&version, skipped_version.as_deref());

            *state.pending.lock().await = Some(update);

            let snap = state.update_and_emit(app, |s| {
                s.status = UpdatePhase::Available;
                s.available_version = Some(version.clone());
                s.release_notes = notes;
                s.release_url = Some(release_url);
                s.pub_date = pub_date;
                s.downloaded_bytes = 0;
                s.total_bytes = None;
                s.progress_percent = None;
                s.dismissed = dismissed;
                s.error = None;
            });

            tray::sync_update_label(app, if dismissed { None } else { Some(version.as_str()) });
            Ok(snap)
        }
        Ok(None) => {
            *state.pending.lock().await = None;
            let snap = state.update_and_emit(app, |s| {
                s.status = if manual {
                    UpdatePhase::UpToDate
                } else {
                    UpdatePhase::Idle
                };
                s.available_version = None;
                s.release_notes = None;
                s.release_url = None;
                s.pub_date = None;
                s.downloaded_bytes = 0;
                s.total_bytes = None;
                s.progress_percent = None;
                s.dismissed = false;
                s.error = None;
            });
            tray::sync_update_label(app, None);
            Ok(snap)
        }
        Err(err) => {
            let raw = err.to_string();
            let friendly = if raw.contains("404") || raw.contains("status code 404") {
                "No published update manifest found yet on GitHub Releases.".to_string()
            } else {
                format!("Could not check for updates: {raw}")
            };

            if manual {
                let snap = state.update_and_emit(app, |s| {
                    s.status = UpdatePhase::Error;
                    s.error = Some(friendly.clone());
                });
                Ok(snap)
            } else {
                // Stay silent on background checks when offline or unreachable.
                Err(friendly)
            }
        }
    }
}

#[tauri::command]
pub fn get_update_state(state: tauri::State<'_, UpdaterState>) -> UpdateStatusPayload {
    state.snapshot()
}

#[tauri::command]
pub async fn check_for_updates(
    app: AppHandle,
    manual: Option<bool>,
) -> Result<UpdateStatusPayload, String> {
    #[cfg(feature = "updater")]
    {
        run_update_check(&app, manual.unwrap_or(true)).await
    }

    #[cfg(not(feature = "updater"))]
    {
        let _ = manual;
        Ok(app.state::<UpdaterState>().snapshot())
    }
}

#[tauri::command]
pub async fn install_available_update(app: AppHandle) -> Result<(), String> {
    #[cfg(feature = "updater")]
    {
        use std::sync::{
            atomic::{AtomicU64, Ordering},
            Arc,
        };
        use std::time::{Duration, Instant};

        let state = app.state::<UpdaterState>();
        let Ok(_guard) = state.op_lock.try_lock() else {
            return Err("An update operation is already in progress.".to_string());
        };

        let cached = state.pending.lock().await.take();
        let update = match cached {
            Some(u) => u,
            None => {
                let updater = build_updater(&app)
                    .map_err(|e| format!("Updater is not configured: {e}"))?;
                updater
                    .check()
                    .await
                    .map_err(|e| format!("Update check failed: {e}"))?
                    .ok_or_else(|| "Overlayrical is already up to date.".to_string())?
            }
        };

        state.update_and_emit(&app, |s| {
            s.status = UpdatePhase::Downloading;
            s.downloaded_bytes = 0;
            s.total_bytes = None;
            s.progress_percent = Some(0);
            s.dismissed = false;
            s.error = None;
        });

        let downloaded = Arc::new(AtomicU64::new(0));
        let downloaded_cb = Arc::clone(&downloaded);
        let app_progress = app.clone();
        let last_emit = Mutex::new(Instant::now() - Duration::from_secs(1));

        let app_finish = app.clone();
        let result = update
            .download_and_install(
                move |chunk_len, content_len| {
                    let next_bytes =
                        downloaded_cb.fetch_add(chunk_len as u64, Ordering::Relaxed) + chunk_len as u64;
                    let pct = compute_download_percent(next_bytes, content_len);
                    let mut guard = lock_or_recover(&last_emit);
                    let finished = content_len.is_some_and(|t| next_bytes >= t);
                    if finished || guard.elapsed() >= Duration::from_millis(120) {
                        *guard = Instant::now();
                        app_progress
                            .state::<UpdaterState>()
                            .update_and_emit(&app_progress, |s| {
                                s.status = UpdatePhase::Downloading;
                                s.downloaded_bytes = next_bytes;
                                s.total_bytes = content_len;
                                s.progress_percent = pct;
                            });
                    }
                },
                move || {
                    app_finish
                        .state::<UpdaterState>()
                        .update_and_emit(&app_finish, |s| {
                            s.status = UpdatePhase::Installing;
                            s.progress_percent = Some(100);
                        });
                },
            )
            .await;

        if let Err(err) = result {
            let msg = format!("Update download/install failed: {err}");
            state.update_and_emit(&app, |s| {
                s.status = UpdatePhase::Error;
                s.error = Some(msg.clone());
            });
            return Err(msg);
        }

        // On Windows NSIS, download_and_install usually exits to let the installer finish;
        // calling restart handles platforms/modes where it returns cleanly.
        app.restart();
    }

    #[cfg(not(feature = "updater"))]
    {
        let _ = app;
        Err("Updates are managed by the Microsoft Store for this build.".to_string())
    }
}

#[tauri::command]
pub fn dismiss_update_version(app: AppHandle, version: String) -> UpdateStatusPayload {
    let normalized = normalize_version(&version);
    let state = app.state::<UpdaterState>();
    let snap = state.update_and_emit(&app, |s| {
        if let Some(ref avail) = s.available_version {
            if normalize_version(avail).eq_ignore_ascii_case(&normalized) {
                s.dismissed = true;
            }
        }
    });
    #[cfg(feature = "updater")]
    crate::tray::sync_update_label(&app, None);
    snap
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_builds_github_release_notes_url() {
        assert_eq!(normalize_version(" v1.2.3 "), "1.2.3");
        assert_eq!(
            build_release_notes_url("1.2.3"),
            "https://github.com/procht-dev/overlayrical/releases/tag/v1.2.3"
        );
        assert_eq!(
            build_release_notes_url("v1.2.3"),
            "https://github.com/procht-dev/overlayrical/releases/tag/v1.2.3"
        );
    }

    #[test]
    fn evaluates_skipped_versions_case_and_prefix_insensitively() {
        assert!(is_version_skipped("1.0.1", Some("v1.0.1")));
        assert!(is_version_skipped("v1.0.1", Some("1.0.1")));
        assert!(!is_version_skipped("1.0.2", Some("1.0.1")));
        assert!(!is_version_skipped("1.0.1", None));
        assert!(!is_version_skipped("1.0.1", Some("")));
    }

    #[test]
    fn computes_clamped_download_percentages() {
        assert_eq!(compute_download_percent(0, None), None);
        assert_eq!(compute_download_percent(500, Some(0)), None);
        assert_eq!(compute_download_percent(250, Some(1000)), Some(25));
        assert_eq!(compute_download_percent(1500, Some(1000)), Some(100));
    }
}
