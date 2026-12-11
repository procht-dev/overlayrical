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
        let playback_token = session
            .PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                n2.notify_one();
                Ok(())
            }))
            .ok()?;

        let n3 = Arc::clone(notify);
        let timeline_token = session
            .TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                n3.notify_one();
                Ok(())
            }))
            .ok()?;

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
    let mut cached_track: Option<TrackInfo> = None;

    loop {
        if let Some((session, source_id)) = pick_preferred_session(&manager_sub.manager) {
            let needs_rebind = active_sub
                .as_ref()
                .map(|sub| sub.source_id != source_id)
                .unwrap_or(true);

            if needs_rebind {
                drop(active_sub.take());
                active_sub =
                    SessionSubscription::attach(session.clone(), source_id, &notify, &media_dirty);
                cached_track = None;
            }

            let fetch_props = media_dirty.swap(false, Ordering::AcqRel) || cached_track.is_none();
            let state = read_session_state(&session, fetch_props, &mut cached_track).await;
            let _ = tx.send(state);
        } else {
            active_sub = None;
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

/// Picks the best available SMTC session, prioritizing Spotify when multiple media apps exist.
fn pick_preferred_session(manager: &SmtcManager) -> Option<(SmtcSession, String)> {
    let sessions = manager.GetSessions().ok();
    if let Some(list) = sessions {
        let count = list.Size().unwrap_or(0);
        let mut spotify_playing: Option<(SmtcSession, String)> = None;
        let mut spotify_any: Option<(SmtcSession, String)> = None;
        let mut first_playing: Option<(SmtcSession, String)> = None;

        for i in 0..count {
            let Ok(session) = list.GetAt(i) else {
                continue;
            };
            let source_id = session
                .SourceAppUserModelId()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let is_playing = is_session_playing(&session);
            let is_spotify = source_id.to_ascii_lowercase().contains("spotify");

            if is_spotify && is_playing && spotify_playing.is_none() {
                spotify_playing = Some((session, source_id));
                break;
            } else if is_spotify && spotify_any.is_none() {
                spotify_any = Some((session, source_id));
            } else if is_playing && first_playing.is_none() {
                first_playing = Some((session, source_id));
            }
        }

        if let Some(found) = spotify_playing {
            return Some(found);
        }
        if let Some(found) = first_playing {
            // Prefer an actively playing session over a paused Spotify session,
            // unless the user only has Spotify open.
            return Some(found);
        }
        if let Some(found) = spotify_any {
            return Some(found);
        }
    }

    manager.GetCurrentSession().ok().map(|session| {
        let source_id = session
            .SourceAppUserModelId()
            .map(|s| s.to_string())
            .unwrap_or_default();
        (session, source_id)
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
    fetch_media_props: bool,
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

    if fetch_media_props {
        *cached_track = match session.TryGetMediaPropertiesAsync() {
            Ok(op) => match op.await {
                Ok(props) => {
                    let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
                    let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
                    let album = props
                        .AlbumTitle()
                        .ok()
                        .map(|s| s.to_string())
                        .filter(|s| !s.trim().is_empty());

                    if title.trim().is_empty() && artist.trim().is_empty() {
                        None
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
                        Some(TrackInfo {
                            title,
                            artist,
                            album,
                            duration_ms,
                            source_app,
                            accent_color,
                        })
                    }
                }
                Err(_) => None,
            },
            Err(_) => None,
        };
    } else if let Some(track) = cached_track.as_mut() {
        if duration_ms > 0 {
            track.duration_ms = duration_ms;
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
}
