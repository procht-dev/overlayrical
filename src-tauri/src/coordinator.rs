use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex, OnceLock, RwLock,
};

use tauri::{async_runtime::JoinHandle, AppHandle, Manager};
use tauri_plugin_store::StoreExt;
use tokio::sync::watch;

use crate::{
    lyrics::{LyricsCandidateSummary, LyricsPayload, LyricsService, EVENT_LYRICS_UPDATED},
    media::{
        create_provider, default_provider_id,
        spotify::{
            load_saved_auth, login_with_pkce, save_auth_async, SpotifyAuthData, SpotifyAuthStatus,
            EVENT_SPOTIFY_AUTH_CHANGED,
        },
        MediaState, PlaybackStatus, EVENT_MEDIA_STATE_CHANGED, PROVIDER_SPOTIFY_API,
        PROVIDER_WINDOWS_SMTC,
    },
    state::{
        emit_to_active_windows, lock_or_recover, read_or_recover, write_or_recover,
        SETTINGS_STORE_FILE,
    },
};

const SEEK_THRESHOLD_MS: u64 = 1_500;
const STORE_KEY_MEDIA_PROVIDER: &str = "mediaProvider";

/// Managed runtime state for active media provider, lyrics service, and Spotify OAuth.
pub struct MediaCoordinatorState {
    media: Arc<RwLock<MediaState>>,
    lyrics: Arc<RwLock<LyricsPayload>>,
    lyrics_service: OnceLock<Arc<LyricsService>>,
    active_provider: Arc<RwLock<String>>,
    provider_task: Mutex<Option<JoinHandle<()>>>,
    coordinator_task: Mutex<Option<JoinHandle<()>>>,
    provider_tx: OnceLock<watch::Sender<MediaState>>,
    spotify_auth: Arc<RwLock<Option<SpotifyAuthData>>>,
    romanize_enabled: Arc<AtomicBool>,
}

impl Default for MediaCoordinatorState {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaCoordinatorState {
    pub fn new() -> Self {
        Self {
            media: Arc::new(RwLock::new(MediaState::default())),
            lyrics: Arc::new(RwLock::new(LyricsPayload::idle())),
            lyrics_service: OnceLock::new(),
            active_provider: Arc::new(RwLock::new(default_provider_id().to_string())),
            provider_task: Mutex::new(None),
            coordinator_task: Mutex::new(None),
            provider_tx: OnceLock::new(),
            spotify_auth: Arc::new(RwLock::new(None)),
            romanize_enabled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn media_snapshot(&self) -> MediaState {
        read_or_recover(&self.media).clone()
    }

    pub fn lyrics_snapshot(&self) -> LyricsPayload {
        read_or_recover(&self.lyrics).clone()
    }

    fn service(&self) -> Result<Arc<LyricsService>, String> {
        self.lyrics_service
            .get()
            .cloned()
            .ok_or_else(|| "Lyrics service not initialized yet".to_string())
    }
}

/// Initializes `LyricsService`, restores saved provider/auth, and starts the coordinator loop.
pub fn start_coordinator(app: &AppHandle) {
    let cache_dir = app
        .path()
        .app_cache_dir()
        .ok()
        .map(|dir| dir.join("lyrics"));

    let state = app.state::<MediaCoordinatorState>();
    let saved_auth = load_saved_auth(app);
    *write_or_recover(&state.spotify_auth) = saved_auth;

    let saved_provider = app
        .store(SETTINGS_STORE_FILE)
        .ok()
        .and_then(|s| s.get(STORE_KEY_MEDIA_PROVIDER))
        .and_then(|v| v.as_str().map(str::to_string))
        .filter(|p| is_supported_provider(p))
        .unwrap_or_else(|| default_provider_id().to_string());

    *write_or_recover(&state.active_provider) = saved_provider.clone();

    let saved_romanize = app
        .store(SETTINGS_STORE_FILE)
        .ok()
        .and_then(|s| s.get("romanizationMode"))
        .and_then(|v| v.as_str().map(|m| m != "off"))
        .unwrap_or(false);
    state.romanize_enabled.store(saved_romanize, Ordering::Release);

    let shared_media = Arc::clone(&state.media);
    let shared_lyrics = Arc::clone(&state.lyrics);
    let shared_romanize = Arc::clone(&state.romanize_enabled);
    let handle = app.clone();

    let (tx, mut rx) = watch::channel(MediaState::default());
    let _ = state.provider_tx.set(tx.clone());

    // Build cache index off the UI thread before starting provider + coordinator loops.
    let coord_join = tauri::async_runtime::spawn(async move {
        let lyrics_service =
            match tokio::task::spawn_blocking(move || Arc::new(LyricsService::new(cache_dir))).await
            {
                Ok(svc) => svc,
                Err(err) => {
                    eprintln!("[overlayrical] lyrics cache init warning: {err}; falling back to RAM-only cache");
                    Arc::new(LyricsService::new(None))
                }
            };

        let _ = handle
            .state::<MediaCoordinatorState>()
            .lyrics_service
            .set(Arc::clone(&lyrics_service));

        spawn_provider_task(&handle, &saved_provider);

        let mut prev_state = MediaState::default();
        let mut prev_track_key: Option<String> = None;
        let generation = Arc::new(AtomicU64::new(0));
        let mut active_fetch: Option<JoinHandle<()>> = None;

        while rx.changed().await.is_ok() {
            let next_state = rx.borrow_and_update().clone();
            let next_track_key = next_state.track.as_ref().map(|t| t.identity_key());

            if should_emit_media_change(&prev_state, &next_state) {
                *write_or_recover(&shared_media) = next_state.clone();
                emit_to_active_windows(&handle, EVENT_MEDIA_STATE_CHANGED, &next_state);
                prev_state = next_state.clone();
            }

            if next_track_key != prev_track_key {
                prev_track_key = next_track_key.clone();
                if let Some(prev_join) = active_fetch.take() {
                    prev_join.abort();
                }

                let gen_id = generation.fetch_add(1, Ordering::SeqCst) + 1;

                let Some(track) = next_state.track.clone() else {
                    let idle = LyricsPayload::idle();
                    *write_or_recover(&shared_lyrics) = idle.clone();
                    emit_to_active_windows(&handle, EVENT_LYRICS_UPDATED, &idle);
                    continue;
                };

                let loading = LyricsPayload::loading(track.identity_key());
                *write_or_recover(&shared_lyrics) = loading.clone();
                emit_to_active_windows(&handle, EVENT_LYRICS_UPDATED, &loading);

                let service = Arc::clone(&lyrics_service);
                let shared_lyrics_clone = Arc::clone(&shared_lyrics);
                let handle_clone = handle.clone();
                let gen_clone = Arc::clone(&generation);
                let romanize_flag = Arc::clone(&shared_romanize);

                let join = tauri::async_runtime::spawn(async move {
                    let mut payload = service.get_or_fetch(&track).await;
                    if romanize_flag.load(Ordering::Acquire) {
                        let svc = Arc::clone(&service);
                        payload = tokio::task::spawn_blocking(move || {
                            svc.romanize_payload(&mut payload);
                            payload
                        })
                        .await
                        .unwrap_or_else(|_| LyricsPayload::idle());
                    }
                    if gen_clone.load(Ordering::SeqCst) == gen_id {
                        *write_or_recover(&shared_lyrics_clone) = payload.clone();
                        emit_to_active_windows(&handle_clone, EVENT_LYRICS_UPDATED, &payload);
                    }
                });

                active_fetch = Some(join);
            }
        }
    });

    *lock_or_recover(&state.coordinator_task) = Some(coord_join);
}

/// Deterministically aborts background provider and coordinator tasks on application exit,
/// ensuring WinRT SMTC subscription tokens are unregistered via `Drop`.
pub fn shutdown(app: &AppHandle) {
    let state = app.state::<MediaCoordinatorState>();
    let provider_task = lock_or_recover(&state.provider_task).take();
    if let Some(task) = provider_task {
        task.abort();
    }
    let coordinator_task = lock_or_recover(&state.coordinator_task).take();
    if let Some(task) = coordinator_task {
        task.abort();
    }
}

fn spawn_provider_task(app: &AppHandle, provider_id: &str) {
    let state = app.state::<MediaCoordinatorState>();
    let Some(tx) = state.provider_tx.get().cloned() else {
        return;
    };

    if let Some(prev) = lock_or_recover(&state.provider_task).take() {
        prev.abort();
    }

    let provider = create_provider(provider_id, app.clone(), Arc::clone(&state.spotify_auth));
    let join = tauri::async_runtime::spawn(async move {
        if let Err(err) = provider.run(tx).await {
            eprintln!(
                "[overlayrical] media provider '{}' stopped: {err}",
                provider.name()
            );
        }
    });

    *lock_or_recover(&state.provider_task) = Some(join);
}

fn is_supported_provider(id: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        id == PROVIDER_WINDOWS_SMTC || id == PROVIDER_SPOTIFY_API
    }
    #[cfg(not(target_os = "windows"))]
    {
        id == PROVIDER_SPOTIFY_API
    }
}

/// Determines whether `next` represents a meaningful state transition worth emitting over IPC.
pub fn should_emit_media_change(prev: &MediaState, next: &MediaState) -> bool {
    let prev_key = prev.track.as_ref().map(|t| t.identity_key());
    let next_key = next.track.as_ref().map(|t| t.identity_key());

    if prev_key != next_key || prev.status != next.status || prev.provider != next.provider {
        return true;
    }

    let prev_accent = prev.track.as_ref().and_then(|t| t.accent_color.as_deref());
    let next_accent = next.track.as_ref().and_then(|t| t.accent_color.as_deref());
    if prev_accent != next_accent {
        return true;
    }

    if next.track.is_none() {
        return false;
    }

    let expected_pos_ms = if prev.status == PlaybackStatus::Playing {
        let elapsed = next
            .anchor_timestamp_ms
            .saturating_sub(prev.anchor_timestamp_ms);
        prev.position_ms.saturating_add(elapsed)
    } else {
        prev.position_ms
    };

    expected_pos_ms.abs_diff(next.position_ms) > SEEK_THRESHOLD_MS
}

#[tauri::command]
pub fn get_media_state(state: tauri::State<'_, MediaCoordinatorState>) -> MediaState {
    state.media_snapshot()
}

#[tauri::command]
pub fn get_current_lyrics(state: tauri::State<'_, MediaCoordinatorState>) -> LyricsPayload {
    state.lyrics_snapshot()
}

#[tauri::command]
pub async fn search_lyrics_candidates(
    state: tauri::State<'_, MediaCoordinatorState>,
    query: Option<String>,
) -> Result<Vec<LyricsCandidateSummary>, String> {
    let service = state.service()?;
    let track = state.media_snapshot().track;
    service
        .search_candidates(track.as_ref(), query.as_deref())
        .await
}

#[tauri::command]
pub async fn select_lyrics_candidate(
    app: AppHandle,
    state: tauri::State<'_, MediaCoordinatorState>,
    record_id: u64,
) -> Result<LyricsPayload, String> {
    let service = state.service()?;
    let track = state
        .media_snapshot()
        .track
        .ok_or_else(|| "No active track playing".to_string())?;

    let mut payload = service.select_candidate(&track, record_id).await?;
    if state.romanize_enabled.load(Ordering::Acquire) {
        let svc = Arc::clone(&service);
        payload = tokio::task::spawn_blocking(move || {
            svc.romanize_payload(&mut payload);
            payload
        })
        .await
        .map_err(|e| format!("romanize task failed: {e}"))?;
    }
    *write_or_recover(&state.lyrics) = payload.clone();
    emit_to_active_windows(&app, EVENT_LYRICS_UPDATED, &payload);
    Ok(payload)
}

#[tauri::command]
pub async fn apply_custom_lrc(
    app: AppHandle,
    state: tauri::State<'_, MediaCoordinatorState>,
    raw_text: String,
) -> Result<LyricsPayload, String> {
    let service = state.service()?;
    let track = state
        .media_snapshot()
        .track
        .ok_or_else(|| "No active track playing".to_string())?;
    let romanize = state.romanize_enabled.load(Ordering::Acquire);

    let payload = tokio::task::spawn_blocking(move || {
        let mut parsed = service.apply_custom_lrc(&track, &raw_text)?;
        if romanize {
            service.romanize_payload(&mut parsed);
        }
        Ok::<_, String>(parsed)
    })
    .await
    .map_err(|e| format!("custom LRC task failed: {e}"))??;

    *write_or_recover(&state.lyrics) = payload.clone();
    emit_to_active_windows(&app, EVENT_LYRICS_UPDATED, &payload);
    Ok(payload)
}

#[tauri::command]
pub async fn clear_lyrics_override(
    app: AppHandle,
    state: tauri::State<'_, MediaCoordinatorState>,
) -> Result<LyricsPayload, String> {
    let service = state.service()?;
    let track = state
        .media_snapshot()
        .track
        .ok_or_else(|| "No active track playing".to_string())?;

    let mut payload = service.clear_override(&track).await;
    if state.romanize_enabled.load(Ordering::Acquire) {
        let svc = Arc::clone(&service);
        payload = tokio::task::spawn_blocking(move || {
            svc.romanize_payload(&mut payload);
            payload
        })
        .await
        .map_err(|e| format!("romanize task failed: {e}"))?;
    }
    *write_or_recover(&state.lyrics) = payload.clone();
    emit_to_active_windows(&app, EVENT_LYRICS_UPDATED, &payload);
    Ok(payload)
}

#[tauri::command]
pub async fn set_track_offset(
    app: AppHandle,
    state: tauri::State<'_, MediaCoordinatorState>,
    offset_ms: i64,
) -> Result<LyricsPayload, String> {
    let service = state.service()?;
    let track = state
        .media_snapshot()
        .track
        .ok_or_else(|| "No active track playing".to_string())?;
    let current = state.lyrics_snapshot();
    let romanize = state.romanize_enabled.load(Ordering::Acquire);

    let payload = tokio::task::spawn_blocking(move || {
        let mut updated = service.set_track_offset(&track, &current, offset_ms);
        if romanize {
            service.romanize_payload(&mut updated);
        }
        updated
    })
    .await
    .map_err(|e| format!("track offset task failed: {e}"))?;

    *write_or_recover(&state.lyrics) = payload.clone();
    emit_to_active_windows(&app, EVENT_LYRICS_UPDATED, &payload);
    Ok(payload)
}

#[tauri::command]
pub async fn set_romanization_enabled(
    app: AppHandle,
    state: tauri::State<'_, MediaCoordinatorState>,
    enabled: bool,
) -> Result<LyricsPayload, String> {
    state.romanize_enabled.store(enabled, Ordering::Release);
    let mut current = state.lyrics_snapshot();
    if enabled {
        let service = state.service()?;
        current = tokio::task::spawn_blocking(move || {
            service.romanize_payload(&mut current);
            current
        })
        .await
        .map_err(|e| format!("romanize task failed: {e}"))?;
        *write_or_recover(&state.lyrics) = current.clone();
        emit_to_active_windows(&app, EVENT_LYRICS_UPDATED, &current);
    }
    Ok(current)
}

#[tauri::command]
pub fn get_active_provider(state: tauri::State<'_, MediaCoordinatorState>) -> String {
    read_or_recover(&state.active_provider).clone()
}

#[tauri::command]
pub async fn set_media_provider(
    app: AppHandle,
    state: tauri::State<'_, MediaCoordinatorState>,
    provider: String,
) -> Result<String, String> {
    if !is_supported_provider(&provider) {
        return Err(format!("Media provider '{provider}' is not supported on this OS"));
    }

    *write_or_recover(&state.active_provider) = provider.clone();

    let app_save = app.clone();
    let provider_save = provider.clone();
    let _ = tokio::task::spawn_blocking(move || {
        if let Ok(store) = app_save.store(SETTINGS_STORE_FILE) {
            store.set(STORE_KEY_MEDIA_PROVIDER, serde_json::json!(provider_save));
            let _ = store.save();
        }
    })
    .await;

    spawn_provider_task(&app, &provider);
    Ok(provider)
}

#[tauri::command]
pub fn get_spotify_auth_status(
    state: tauri::State<'_, MediaCoordinatorState>,
) -> SpotifyAuthStatus {
    let guard = read_or_recover(&state.spotify_auth);
    SpotifyAuthStatus::from_auth(guard.as_ref(), None)
}

#[tauri::command]
pub async fn start_spotify_login(
    app: AppHandle,
    state: tauri::State<'_, MediaCoordinatorState>,
    client_id: String,
) -> Result<SpotifyAuthStatus, String> {
    login_with_pkce(&app, &client_id, &state.spotify_auth).await
}

#[tauri::command]
pub async fn logout_spotify(
    app: AppHandle,
    state: tauri::State<'_, MediaCoordinatorState>,
) -> Result<SpotifyAuthStatus, String> {
    *write_or_recover(&state.spotify_auth) = None;
    save_auth_async(app.clone(), None).await;
    let status = SpotifyAuthStatus::from_auth(None, None);
    emit_to_active_windows(&app, EVENT_SPOTIFY_AUTH_CHANGED, &status);
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::TrackInfo;

    fn sample_state(pos: u64, ts: u64, status: PlaybackStatus) -> MediaState {
        MediaState {
            track: Some(TrackInfo {
                title: "Song".to_string(),
                artist: "Artist".to_string(),
                album: None,
                duration_ms: 200_000,
                source_app: Some("Spotify.exe".to_string()),
                accent_color: None,
            }),
            status,
            position_ms: pos,
            anchor_timestamp_ms: ts,
            provider: "windows-smtc".to_string(),
        }
    }

    #[test]
    fn suppresses_redundant_playing_ticks_within_seek_threshold() {
        let prev = sample_state(10_000, 1_000_000, PlaybackStatus::Playing);
        let next = sample_state(15_200, 1_005_000, PlaybackStatus::Playing);
        assert!(!should_emit_media_change(&prev, &next));
    }

    #[test]
    fn detects_seek_beyond_threshold() {
        let prev = sample_state(10_000, 1_000_000, PlaybackStatus::Playing);
        let next = sample_state(45_000, 1_005_000, PlaybackStatus::Playing);
        assert!(should_emit_media_change(&prev, &next));
    }

    #[test]
    fn emits_on_play_pause_toggle() {
        let prev = sample_state(10_000, 1_000_000, PlaybackStatus::Playing);
        let next = sample_state(10_000, 1_000_500, PlaybackStatus::Paused);
        assert!(should_emit_media_change(&prev, &next));
    }

    #[test]
    fn emits_when_late_album_art_accent_color_arrives() {
        let prev = sample_state(10_000, 1_000_000, PlaybackStatus::Playing);
        let mut next = sample_state(10_300, 1_000_300, PlaybackStatus::Playing);
        if let Some(ref mut track) = next.track {
            track.accent_color = Some("#7dd3fc".to_string());
        }
        assert!(should_emit_media_change(&prev, &next));
    }
}
