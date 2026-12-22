use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::{watch, Notify};
use windows::{
    Foundation::TypedEventHandler,
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as SmtcSession,
        GlobalSystemMediaTransportControlsSessionManager as SmtcManager,
        GlobalSystemMediaTransportControlsSessionMediaProperties as SmtcMediaProps,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as WinPlaybackStatus,
    },
    Storage::Streams::DataReader,
};

use super::{
    color::extract_accent_color_hex, now_unix_ms, BoxFuture, MediaProvider, MediaState,
    PlaybackStatus, TrackInfo,
};

/// Difference between Windows FILETIME epoch (1601-01-01) and Unix epoch (1970-01-01)
/// in 100-nanosecond ticks.
const FILETIME_UNIX_DIFF_100NS: i64 = 116_444_736_000_000_000;
const TICKS_PER_MS: i64 = 10_000;
const MEDIA_PROPS_TIMEOUT: Duration = Duration::from_millis(500);

/// Known Chromium/CEF game launchers whose silent looping home-screen videos
/// register fake `Playing` SMTC sessions and should never hijack lyrics tracking.
const IGNORED_NON_MEDIA_SOURCES: &[&str] = &[
    "riotclient",
    "epicgameslauncher",
    "epicwebhelper",
    "battle.net",
    "eadesktop",
    "eabackgroundservice",
    "ubisoftconnect",
    "upc.exe",
    "galaxyclient",
];

/// Returns true when a Windows SMTC `SourceAppUserModelId` belongs to a known
/// non-media game launcher rather than an audio/video player or browser.
pub fn is_ignored_non_media_source(source_id: &str) -> bool {
    let lower = source_id.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    IGNORED_NON_MEDIA_SOURCES
        .iter()
        .any(|marker| lower.contains(marker))
}

/// Priority rank for Windows SMTC sessions (lower wins):
/// `0` = Spotify playing, `1` = other app playing, `2` = Spotify paused/stopped,
/// `3` = Windows current-session fallback, `4` = other paused/stopped session.
pub fn session_priority_rank(
    source_id: &str,
    is_playing: bool,
    is_current_fallback: bool,
) -> u8 {
    let is_spotify = source_id.to_ascii_lowercase().contains("spotify");
    if is_spotify && is_playing {
        0
    } else if is_playing {
        1
    } else if is_spotify {
        2
    } else if is_current_fallback {
        3
    } else {
        4
    }
}

/// Zero-auth Windows System Media Transport Controls provider.
pub struct SmtcProvider;

impl SmtcProvider {
    pub fn new() -> Self {
        Self
    }
}

impl MediaProvider for SmtcProvider {
    fn name(&self) -> &'static str {
        "windows-smtc"
    }

    fn run<'a>(&'a self, tx: watch::Sender<MediaState>) -> BoxFuture<'a, Result<(), String>> {
        Box::pin(async move { run_smtc_loop(tx).await })
    }
}

struct SessionSubscription {
    session: SmtcSession,
    source_id: String,
    media_token: i64,
    playback_token: i64,
    timeline_token: i64,
}

impl SessionSubscription {
    fn attach(
        session: SmtcSession,
        source_id: String,
        notify: &Arc<Notify>,
        media_dirty: &Arc<AtomicBool>,
    ) -> Option<Self> {
        let n1 = Arc::clone(notify);
        let md1 = Arc::clone(media_dirty);
        let media_token = session
            .MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                md1.store(true, Ordering::Release);
                n1.notify_one();
                Ok(())
            }))
            .ok()?;

        let n2 = Arc::clone(notify);
        let playback_token = match session.PlaybackInfoChanged(&TypedEventHandler::new(
            move |_, _| {
                n2.notify_one();
                Ok(())
            },
        )) {
            Ok(token) => token,
            Err(_) => {
                let _ = session.RemoveMediaPropertiesChanged(media_token);
                return None;
            }
        };

        let n3 = Arc::clone(notify);
        let timeline_token = match session.TimelinePropertiesChanged(&TypedEventHandler::new(
            move |_, _| {
                n3.notify_one();
                Ok(())
            },
        )) {
            Ok(token) => token,
            Err(_) => {
                let _ = session.RemovePlaybackInfoChanged(playback_token);
                let _ = session.RemoveMediaPropertiesChanged(media_token);
                return None;
            }
        };

        Some(Self {
            session,
            source_id,
            media_token,
            playback_token,
            timeline_token,
        })
    }
}

impl Drop for SessionSubscription {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.media_token);
        let _ = self.session.RemovePlaybackInfoChanged(self.playback_token);
        let _ = self
            .session
            .RemoveTimelinePropertiesChanged(self.timeline_token);
    }
}

/// Lightweight watcher attached to higher-ranked `Playing` sessions that were skipped
/// because their metadata was momentarily blank or timed out, so `run_smtc_loop` wakes
/// immediately the moment real `Title`/`Artist` metadata arrives.
struct SkippedPlayingWatcher {
    session: SmtcSession,
    media_token: i64,
}

impl SkippedPlayingWatcher {
    fn attach(
        session: SmtcSession,
        notify: &Arc<Notify>,
        media_dirty: &Arc<AtomicBool>,
    ) -> Option<Self> {
        let n = Arc::clone(notify);
        let md = Arc::clone(media_dirty);
        let media_token = session
            .MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                md.store(true, Ordering::Release);
                n.notify_one();
                Ok(())
            }))
            .ok()?;
        Some(Self {
            session,
            media_token,
        })
    }
}

impl Drop for SkippedPlayingWatcher {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.media_token);
    }
}

struct ManagerSubscription {
    manager: SmtcManager,
    sessions_token: i64,
    current_token: i64,
}

impl ManagerSubscription {
    fn attach(
        manager: SmtcManager,
        notify: &Arc<Notify>,
        media_dirty: &Arc<AtomicBool>,
    ) -> Result<Self, String> {
        let n_sessions = Arc::clone(notify);
        let md_sessions = Arc::clone(media_dirty);
        let sessions_token = manager
            .SessionsChanged(&TypedEventHandler::new(move |_, _| {
                md_sessions.store(true, Ordering::Release);
                n_sessions.notify_one();
                Ok(())
            }))
            .map_err(|e| format!("SMTC SessionsChanged subscribe failed: {e}"))?;

        let n_current = Arc::clone(notify);
        let md_current = Arc::clone(media_dirty);
        let current_token =
            match manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
                md_current.store(true, Ordering::Release);
                n_current.notify_one();
                Ok(())
            })) {
                Ok(token) => token,
                Err(e) => {
                    let _ = manager.RemoveSessionsChanged(sessions_token);
                    return Err(format!("SMTC CurrentSessionChanged subscribe failed: {e}"));
                }
            };

        Ok(Self {
            manager,
            sessions_token,
            current_token,
        })
    }
}

impl Drop for ManagerSubscription {
    fn drop(&mut self) {
        let _ = self.manager.RemoveSessionsChanged(self.sessions_token);
        let _ = self.manager.RemoveCurrentSessionChanged(self.current_token);
    }
}

async fn run_smtc_loop(tx: watch::Sender<MediaState>) -> Result<(), String> {
    let manager = SmtcManager::RequestAsync()
        .map_err(|e| format!("SMTC RequestAsync failed: {e}"))?
        .await
        .map_err(|e| format!("SMTC manager await failed: {e}"))?;

    let notify = Arc::new(Notify::new());
    let media_dirty = Arc::new(AtomicBool::new(true));

    let manager_sub = ManagerSubscription::attach(manager, &notify, &media_dirty)?;

    let mut active_sub: Option<SessionSubscription> = None;
    let mut skipped_playing_watchers: Vec<SkippedPlayingWatcher> = Vec::new();
    let mut cached_track: Option<TrackInfo> = None;

    loop {
        // Consume `media_dirty` BEFORE awaiting WinRT calls so any `MediaPropertiesChanged`
        // firing mid-probe re-sets the flag and triggers the next wakeup cleanly.
        let dirty = media_dirty.swap(false, Ordering::AcqRel);

        if let Some(selected) = pick_preferred_session(
            &manager_sub.manager,
            active_sub.as_ref(),
            dirty,
            cached_track.is_some(),
        )
        .await
        {
            let needs_rebind = active_sub
                .as_ref()
                .map(|sub| sub.session != selected.session || sub.source_id != selected.source_id)
                .unwrap_or(true);

            // Re-sync lightweight watchers on any higher-ranked `Playing` sessions we skipped
            // due to transient blank/timed-out metadata so they wake us as soon as metadata lands.
            skipped_playing_watchers.clear();
            for skipped in selected.skipped_playing {
                if let Some(watcher) =
                    SkippedPlayingWatcher::attach(skipped, &notify, &media_dirty)
                {
                    skipped_playing_watchers.push(watcher);
                }
            }

            let mut prefetched_props = selected.prefetched_props;
            if needs_rebind {
                drop(active_sub.take());
                active_sub = SessionSubscription::attach(
                    selected.session.clone(),
                    selected.source_id,
                    &notify,
                    &media_dirty,
                );
                cached_track = None;
                // Close the narrow subscribe-after-probe race on a brand-new bind: if the
                // track updated between probing and `attach`, grab the post-attach metadata.
                if matches!(prefetched_props, PrefetchedProps::Available(_)) {
                    if let PropsProbe::Metadata(fresh) =
                        probe_media_props_bounded(&selected.session).await
                    {
                        prefetched_props = PrefetchedProps::Available(fresh);
                    }
                }
            }

            let state = read_session_state(
                &selected.session,
                prefetched_props,
                &mut cached_track,
            )
            .await;
            let _ = tx.send(state);
        } else {
            active_sub = None;
            skipped_playing_watchers.clear();
            cached_track = None;
            let _ = tx.send(MediaState {
                track: None,
                status: PlaybackStatus::Stopped,
                position_ms: 0,
                anchor_timestamp_ms: now_unix_ms(),
                provider: "windows-smtc".to_string(),
            });
        }

        // Wait purely on OS event notifications (0% idle CPU) and coalesce bursts.
        notify.notified().await;
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

enum PropsProbe {
    Metadata(SmtcMediaProps),
    Blank,
    Unavailable,
}

enum PrefetchedProps {
    /// Active session already has fresh cached track metadata; skip WinRT property query.
    ReuseCached,
    /// Metadata was already fetched during session selection and contains a non-empty title/artist.
    Available(SmtcMediaProps),
    /// Candidate was probed and confirmed to have blank title & artist.
    Empty,
}

struct SelectedSession {
    session: SmtcSession,
    source_id: String,
    prefetched_props: PrefetchedProps,
    /// Higher-ranked `Playing` sessions skipped due to blank/unavailable metadata so we
    /// still listen for their `MediaPropertiesChanged` events instead of stalling on a paused app.
    skipped_playing: Vec<SmtcSession>,
}

fn props_have_metadata(props: &SmtcMediaProps) -> bool {
    let has_title = props
        .Title()
        .ok()
        .is_some_and(|s| !s.to_string().trim().is_empty());
    let has_artist = props
        .Artist()
        .ok()
        .is_some_and(|s| !s.to_string().trim().is_empty());
    has_title || has_artist
}

async fn probe_media_props_bounded(session: &SmtcSession) -> PropsProbe {
    let Ok(op) = session.TryGetMediaPropertiesAsync() else {
        return PropsProbe::Unavailable;
    };
    match tokio::time::timeout(MEDIA_PROPS_TIMEOUT, op).await {
        Ok(Ok(props)) => {
            if props_have_metadata(&props) {
                PropsProbe::Metadata(props)
            } else {
                PropsProbe::Blank
            }
        }
        _ => PropsProbe::Unavailable,
    }
}

/// Picks the best available SMTC session, skipping non-media game launchers and
/// demoting blank-metadata sessions behind any session with a real track title/artist.
async fn pick_preferred_session(
    manager: &SmtcManager,
    active_sub: Option<&SessionSubscription>,
    media_dirty: bool,
    has_cached_track: bool,
) -> Option<SelectedSession> {
    let current_session = manager.GetCurrentSession().ok();
    let mut candidates: Vec<(u8, usize, bool, SmtcSession, String)> = Vec::new();

    if let Ok(list) = manager.GetSessions() {
        let count = list.Size().unwrap_or(0);
        for i in 0..count {
            let Ok(session) = list.GetAt(i) else {
                continue;
            };
            let source_id = session
                .SourceAppUserModelId()
                .map(|s| s.to_string())
                .unwrap_or_default();
            if is_ignored_non_media_source(&source_id) {
                continue;
            }
            let is_playing = is_session_playing(&session);
            let is_current = current_session.as_ref().is_some_and(|cur| *cur == session);
            let rank = session_priority_rank(&source_id, is_playing, is_current);
            candidates.push((rank, i as usize, is_playing, session, source_id));
        }
    }

    if let Some(cur) = current_session {
        if !candidates.iter().any(|(_, _, _, s, _)| *s == cur) {
            let source_id = cur
                .SourceAppUserModelId()
                .map(|s| s.to_string())
                .unwrap_or_default();
            if !is_ignored_non_media_source(&source_id) {
                let is_playing = is_session_playing(&cur);
                let rank = session_priority_rank(&source_id, is_playing, true);
                candidates.push((rank, usize::MAX, is_playing, cur, source_id));
            }
        }
    }

    candidates.sort_by_key(|(rank, idx, _, _, _)| (*rank, *idx));

    let mut fallback_empty: Option<(SmtcSession, String)> = None;
    let mut skipped_playing: Vec<SmtcSession> = Vec::new();

    for (_, _, is_playing, session, source_id) in candidates {
        let is_active =
            active_sub.is_some_and(|sub| sub.session == session && sub.source_id == source_id);

        // Fast path: already bound to this top-ranked session with valid cached metadata
        // and no `MediaPropertiesChanged` event arrived, so skip WinRT property probing.
        if !media_dirty && has_cached_track && is_active {
            return Some(SelectedSession {
                session,
                source_id,
                prefetched_props: PrefetchedProps::ReuseCached,
                skipped_playing,
            });
        }

        match probe_media_props_bounded(&session).await {
            PropsProbe::Metadata(props) => {
                return Some(SelectedSession {
                    session,
                    source_id,
                    prefetched_props: PrefetchedProps::Available(props),
                    skipped_playing,
                });
            }
            PropsProbe::Unavailable if is_active && has_cached_track => {
                // Transient WinRT timeout/IPC hiccup on our active session: preserve cached track
                // instead of wiping lyrics or demoting to a stale paused session.
                return Some(SelectedSession {
                    session,
                    source_id,
                    prefetched_props: PrefetchedProps::ReuseCached,
                    skipped_playing,
                });
            }
            PropsProbe::Blank | PropsProbe::Unavailable => {
                if is_playing {
                    skipped_playing.push(session.clone());
                }
                if fallback_empty.is_none() {
                    fallback_empty = Some((session, source_id));
                }
            }
        }
    }

    fallback_empty.map(|(session, source_id)| {
        // Don't attach a duplicate skipped watcher for the session we're about to bind directly.
        skipped_playing.retain(|s| *s != session);
        SelectedSession {
            session,
            source_id,
            prefetched_props: PrefetchedProps::Empty,
            skipped_playing,
        }
    })
}

fn is_session_playing(session: &SmtcSession) -> bool {
    session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .map(|s| s == WinPlaybackStatus::Playing)
        .unwrap_or(false)
}

fn map_playback_status(status: WinPlaybackStatus) -> PlaybackStatus {
    if status == WinPlaybackStatus::Playing {
        PlaybackStatus::Playing
    } else if status == WinPlaybackStatus::Paused {
        PlaybackStatus::Paused
    } else {
        PlaybackStatus::Stopped
    }
}

async fn read_session_state(
    session: &SmtcSession,
    prefetched_props: PrefetchedProps,
    cached_track: &mut Option<TrackInfo>,
) -> MediaState {
    let source_app = session
        .SourceAppUserModelId()
        .ok()
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty());

    let playback_status = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .map(map_playback_status)
        .unwrap_or(PlaybackStatus::Stopped);

    let timeline = session.GetTimelineProperties().ok();
    let (anchor_pos_ms, duration_ms, last_updated_ticks) = match timeline {
        Some(tp) => {
            let pos_ticks = tp.Position().map(|t| t.Duration).unwrap_or(0);
            let start_ticks = tp.StartTime().map(|t| t.Duration).unwrap_or(0);
            let end_ticks = tp.EndTime().map(|t| t.Duration).unwrap_or(0);
            let updated_ticks = tp.LastUpdatedTime().map(|dt| dt.UniversalTime).unwrap_or(0);

            let pos_ms = (pos_ticks.max(0) / TICKS_PER_MS) as u64;
            let dur_ms = ((end_ticks - start_ticks).max(0) / TICKS_PER_MS) as u64;
            (pos_ms, dur_ms, updated_ticks)
        }
        None => (0, 0, 0),
    };

    let now_filetime = current_filetime_100ns();
    let position_ms = compute_anchor_position_ms(
        anchor_pos_ms,
        duration_ms,
        last_updated_ticks,
        now_filetime,
        playback_status == PlaybackStatus::Playing,
    );

    match prefetched_props {
        PrefetchedProps::Available(props) => {
            let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
            let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
            let album = props
                .AlbumTitle()
                .ok()
                .map(|s| s.to_string())
                .filter(|s| !s.trim().is_empty());

            if title.trim().is_empty() && artist.trim().is_empty() {
                *cached_track = None;
            } else {
                let prev_same_accent = cached_track.as_ref().and_then(|prev| {
                    if prev.title.eq_ignore_ascii_case(&title)
                        && prev.artist.eq_ignore_ascii_case(&artist)
                    {
                        prev.accent_color.clone()
                    } else {
                        None
                    }
                });
                let accent_color = tokio::task::spawn_blocking(move || {
                    read_thumbnail_accent_color_sync(&props)
                })
                .await
                .ok()
                .flatten()
                .or(prev_same_accent);
                *cached_track = Some(TrackInfo {
                    title,
                    artist,
                    album,
                    duration_ms,
                    source_app,
                    accent_color,
                });
            }
        }
        PrefetchedProps::Empty => {
            *cached_track = None;
        }
        PrefetchedProps::ReuseCached => {
            if let Some(track) = cached_track.as_mut() {
                if duration_ms > 0 {
                    track.duration_ms = duration_ms;
                }
            }
        }
    }

    MediaState {
        track: cached_track.clone(),
        status: playback_status,
        position_ms,
        anchor_timestamp_ms: now_unix_ms(),
        provider: "windows-smtc".to_string(),
    }
}

const MAX_THUMBNAIL_BYTES: usize = 4 * 1024 * 1024;

fn read_thumbnail_accent_color_sync(props: &SmtcMediaProps) -> Option<String> {
    let thumb_ref = props.Thumbnail().ok()?;
    let stream = thumb_ref.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()? as usize;
    if size == 0 || size > MAX_THUMBNAIL_BYTES {
        return None;
    }

    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let loaded = reader.LoadAsync(size as u32).ok()?.join().ok()? as usize;
    if loaded == 0 {
        return None;
    }

    let mut bytes = vec![0u8; loaded];
    reader.ReadBytes(&mut bytes).ok()?;
    extract_accent_color_hex(&bytes)
}

/// Returns the current system UTC time in Windows FILETIME 100ns ticks.
pub fn current_filetime_100ns() -> i64 {
    let unix_100ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_nanos() / 100) as i64)
        .unwrap_or(0);
    unix_100ns + FILETIME_UNIX_DIFF_100NS
}

/// Advances an SMTC timeline anchor to the current time when actively playing,
/// clamping cleanly to `[0, duration_ms]` (when `duration_ms > 0`).
pub fn compute_anchor_position_ms(
    anchor_pos_ms: u64,
    duration_ms: u64,
    last_updated_filetime_100ns: i64,
    now_filetime_100ns: i64,
    is_playing: bool,
) -> u64 {
    let elapsed_ms = if is_playing
        && last_updated_filetime_100ns > 0
        && now_filetime_100ns > last_updated_filetime_100ns
    {
        ((now_filetime_100ns - last_updated_filetime_100ns) / TICKS_PER_MS) as u64
    } else {
        0
    };

    let raw = anchor_pos_ms.saturating_add(elapsed_ms);
    if duration_ms > 0 {
        raw.min(duration_ms)
    } else {
        raw
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advances_position_when_playing_and_clamps_to_duration() {
        let last_updated = 133_000_000_000_000_000;
        let now = last_updated + 5_000 * TICKS_PER_MS; // +5000ms
        assert_eq!(
            compute_anchor_position_ms(10_000, 180_000, last_updated, now, true),
            15_000
        );
        assert_eq!(
            compute_anchor_position_ms(178_000, 180_000, last_updated, now, true),
            180_000
        );
    }

    #[test]
    fn does_not_advance_position_when_paused() {
        let last_updated = 133_000_000_000_000_000;
        let now = last_updated + 5_000 * TICKS_PER_MS;
        assert_eq!(
            compute_anchor_position_ms(10_000, 180_000, last_updated, now, false),
            10_000
        );
    }

    #[test]
    fn ignores_non_media_game_launchers_only() {
        assert!(is_ignored_non_media_source("RiotClientUx.exe"));
        assert!(is_ignored_non_media_source("RiotClientServices.exe"));
        assert!(is_ignored_non_media_source("EpicGamesLauncher.exe"));
        assert!(is_ignored_non_media_source("Battle.net.exe"));
        assert!(is_ignored_non_media_source("EADesktop.exe"));
        assert!(is_ignored_non_media_source("UbisoftConnect.exe"));
        assert!(is_ignored_non_media_source("GalaxyClient.exe"));

        assert!(!is_ignored_non_media_source("Spotify.exe"));
        assert!(!is_ignored_non_media_source(
            "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"
        ));
        assert!(!is_ignored_non_media_source("chrome.exe"));
        assert!(!is_ignored_non_media_source("msedge.exe"));
        assert!(!is_ignored_non_media_source("firefox.exe"));
        assert!(!is_ignored_non_media_source("AppleInc.AppleMusic_nzyj5cx40ttqa!App"));
        assert!(!is_ignored_non_media_source("vlc.exe"));
        assert!(!is_ignored_non_media_source(""));
    }

    #[test]
    fn ranks_session_priority_tiers_cleanly() {
        let spotify_playing = session_priority_rank("Spotify.exe", true, false);
        let browser_playing = session_priority_rank("chrome.exe", true, false);
        let spotify_paused = session_priority_rank("Spotify.exe", false, false);
        let current_paused = session_priority_rank("chrome.exe", false, true);
        let other_paused = session_priority_rank("vlc.exe", false, false);

        assert!(spotify_playing < browser_playing);
        assert!(browser_playing < spotify_paused);
        assert!(spotify_paused < current_paused);
        assert!(current_paused < other_paused);
    }
}
