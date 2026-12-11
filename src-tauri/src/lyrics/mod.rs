pub mod cache;
pub mod lrclib;
pub mod parser;
pub mod romanize;

use std::{path::PathBuf, sync::Arc};

use serde::{Deserialize, Serialize};

use self::{
    cache::LyricsCache,
    lrclib::{clean_media_metadata, extract_primary_artist, LrclibClient, LrclibRecord},
    parser::{parse_lrc, LyricLine},
};
use crate::media::TrackInfo;

/// Tauri event emitted when lyrics for the active track are loading, resolved, or cleared.
pub const EVENT_LYRICS_UPDATED: &str = "lyrics://updated";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum LyricsStatus {
    Idle,
    Loading,
    Synced,
    Plain,
    Instrumental,
    NotFound,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LyricsPayload {
    pub track_key: String,
    pub status: LyricsStatus,
    pub lines: Vec<LyricLine>,
    pub plain_lyrics: Option<String>,
    pub source: Option<String>,
    pub error: Option<String>,
    #[serde(default)]
    pub manual_override: bool,
    #[serde(default)]
    pub track_offset_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LyricsCandidateSummary {
    pub id: u64,
    pub track_name: String,
    pub artist_name: String,
    pub album_name: Option<String>,
    pub duration_sec: Option<u64>,
    pub has_synced: bool,
    pub instrumental: bool,
    pub preview_line: Option<String>,
}

impl LyricsPayload {
    pub fn idle() -> Self {
        Self {
            track_key: String::new(),
            status: LyricsStatus::Idle,
            lines: Vec::new(),
            plain_lyrics: None,
            source: None,
            error: None,
            manual_override: false,
            track_offset_ms: 0,
        }
    }

    pub fn loading(track_key: String) -> Self {
        Self {
            track_key,
            status: LyricsStatus::Loading,
            lines: Vec::new(),
            plain_lyrics: None,
            source: None,
            error: None,
            manual_override: false,
            track_offset_ms: 0,
        }
    }
}

/// High-level lyrics service combining memory/disk cache, LRCLIB HTTP client, and LRC parser.
pub struct LyricsService {
    client: LrclibClient,
    cache: Arc<LyricsCache>,
}

impl LyricsService {
    pub fn new(cache_dir: Option<PathBuf>) -> Self {
        Self {
            client: LrclibClient::new(),
            cache: Arc::new(LyricsCache::new(cache_dir)),
        }
    }

    fn track_duration_sec(track: &TrackInfo) -> Option<u64> {
        (track.duration_ms > 0).then_some((track.duration_ms + 500) / 1000)
    }

    /// Resolves lyrics for `track`, checking memory/disk cache (including offline duration fallback)
    /// first and falling back to LRCLIB.
    pub async fn get_or_fetch(&self, track: &TrackInfo) -> LyricsPayload {
        let duration_sec = Self::track_duration_sec(track);
        let key = LyricsCache::build_key(&track.artist, &track.title, duration_sec);

        let cache = Arc::clone(&self.cache);
        let artist_lookup = track.artist.clone();
        let title_lookup = track.title.clone();
        let cached = tokio::task::spawn_blocking(move || {
            cache.get_for_track(&artist_lookup, &title_lookup, duration_sec)
        })
        .await
        .ok()
        .flatten();
        if let Some(cached) = cached {
            return cached;
        }

        if track.title.trim().is_empty() || track.artist.trim().is_empty() {
            return LyricsPayload {
                track_key: key,
                status: LyricsStatus::NotFound,
                lines: Vec::new(),
                plain_lyrics: None,
                source: None,
                error: Some("Missing track title or artist metadata".to_string()),
                manual_override: false,
                track_offset_ms: 0,
            };
        }

        match self
            .client
            .fetch_lyrics(
                &track.artist,
                &track.title,
                track.album.as_deref(),
                duration_sec,
            )
            .await
        {
            Ok(outcome) => match outcome.record {
                Some(record) => {
                    let payload = record_to_payload(
                        &key,
                        record,
                        outcome.source.map(str::to_string),
                        false,
                    );
                    let cache = Arc::clone(&self.cache);
                    let key_save = key.clone();
                    let artist_save = track.artist.clone();
                    let title_save = track.title.clone();
                    let payload_save = payload.clone();
                    let dur = duration_sec.unwrap_or(0);
                    let _ = tokio::task::spawn_blocking(move || {
                        cache.insert(
                            &key_save,
                            &artist_save,
                            &title_save,
                            dur,
                            &payload_save,
                            false,
                            false,
                        );
                    })
                    .await;
                    payload
                }
                None => {
                    let payload = LyricsPayload {
                        track_key: key.clone(),
                        status: LyricsStatus::NotFound,
                        lines: Vec::new(),
                        plain_lyrics: None,
                        source: None,
                        error: None,
                        manual_override: false,
                        track_offset_ms: 0,
                    };
                    let cache = Arc::clone(&self.cache);
                    let key_save = key.clone();
                    let artist_save = track.artist.clone();
                    let title_save = track.title.clone();
                    let payload_save = payload.clone();
                    let dur = duration_sec.unwrap_or(0);
                    let _ = tokio::task::spawn_blocking(move || {
                        cache.insert(
                            &key_save,
                            &artist_save,
                            &title_save,
                            dur,
                            &payload_save,
                            true,
                            false,
                        );
                    })
                    .await;
                    payload
                }
            },
            Err(err) => LyricsPayload {
                track_key: key,
                status: LyricsStatus::Error,
                lines: Vec::new(),
                plain_lyrics: None,
                source: None,
                error: Some(err),
                manual_override: false,
                track_offset_ms: 0,
            },
        }
    }

    /// Searches LRCLIB candidates for the manual Lyric Picker.
    pub async fn search_candidates(
        &self,
        track: Option<&TrackInfo>,
        custom_query: Option<&str>,
    ) -> Result<Vec<LyricsCandidateSummary>, String> {
        let records = if let Some(q) = custom_query.map(str::trim).filter(|s| !s.is_empty()) {
            self.client.search_candidates(None, None, Some(q)).await?
        } else if let Some(t) = track {
            let (clean_artist, clean_title) = clean_media_metadata(&t.artist, &t.title);
            let primary = extract_primary_artist(&clean_artist);
            let mut list = self
                .client
                .search_candidates(Some(primary), Some(&clean_title), None)
                .await?;
            if list.is_empty() {
                let free = format!("{primary} {clean_title}");
                list = self.client.search_candidates(None, None, Some(&free)).await?;
            }
            list
        } else {
            Vec::new()
        };

        Ok(records
            .into_iter()
            .take(25)
            .map(summarize_record)
            .collect())
    }

    /// Fetches a specific LRCLIB record by ID and pins it as a permanent manual override.
    pub async fn select_candidate(&self, track: &TrackInfo, record_id: u64) -> Result<LyricsPayload, String> {
        let duration_sec = Self::track_duration_sec(track);
        let key = LyricsCache::build_key(&track.artist, &track.title, duration_sec);
        let record = self.client.fetch_by_id(record_id).await?;
        let payload = record_to_payload(&key, record, Some("manual".to_string()), true);

        let cache = Arc::clone(&self.cache);
        let key_save = key.clone();
        let artist_save = track.artist.clone();
        let title_save = track.title.clone();
        let payload_save = payload.clone();
        let dur = duration_sec.unwrap_or(0);
        let _ = tokio::task::spawn_blocking(move || {
            cache.insert(
                &key_save,
                &artist_save,
                &title_save,
                dur,
                &payload_save,
                false,
                true,
            );
        })
        .await;
        Ok(payload)
    }

    /// Imports user-pasted LRC (or plain) text locally for offline songs with no online match.
    pub fn apply_custom_lrc(&self, track: &TrackInfo, raw_text: &str) -> Result<LyricsPayload, String> {
        let trimmed = raw_text.trim();
        if trimmed.is_empty() {
            return Err("Lyrics text cannot be empty".to_string());
        }
        let duration_sec = Self::track_duration_sec(track);
        let key = LyricsCache::build_key(&track.artist, &track.title, duration_sec);

        let lines = parse_lrc(trimmed);
        let payload = if !lines.is_empty() {
            LyricsPayload {
                track_key: key.clone(),
                status: LyricsStatus::Synced,
                lines,
                plain_lyrics: Some(trimmed.to_string()),
                source: Some("manual-lrc".to_string()),
                error: None,
                manual_override: true,
                track_offset_ms: 0,
            }
        } else {
            LyricsPayload {
                track_key: key.clone(),
                status: LyricsStatus::Plain,
                lines: Vec::new(),
                plain_lyrics: Some(trimmed.to_string()),
                source: Some("manual-lrc".to_string()),
                error: None,
                manual_override: true,
                track_offset_ms: 0,
            }
        };

        self.cache.insert(
            &key,
            &track.artist,
            &track.title,
            duration_sec.unwrap_or(0),
            &payload,
            false,
            true,
        );
        Ok(payload)
    }

    /// Persists a per-track timing offset (`±ms`) in the cache for the given track.
    pub fn set_track_offset(
        &self,
        track: &TrackInfo,
        current: &LyricsPayload,
        offset_ms: i64,
    ) -> LyricsPayload {
        let duration_sec = Self::track_duration_sec(track);
        let key = LyricsCache::build_key(&track.artist, &track.title, duration_sec);
        let clamped = offset_ms.clamp(-10_000, 10_000);
        self.cache.set_track_offset(
            &key,
            &track.artist,
            &track.title,
            duration_sec.unwrap_or(0),
            current,
            clamped,
        )
    }

    /// Populates `romanized` strings on synced lines (lazy, fast no-op for Latin songs).
    pub fn romanize_payload(&self, payload: &mut LyricsPayload) {
        if payload.status == LyricsStatus::Synced && !payload.lines.is_empty() {
            romanize::romanize_lines(&mut payload.lines);
        }
    }

    /// Clears the cached override for `track` and re-fetches automatically.
    pub async fn clear_override(&self, track: &TrackInfo) -> LyricsPayload {
        let duration_sec = Self::track_duration_sec(track);
        let key = LyricsCache::build_key(&track.artist, &track.title, duration_sec);
        let cache = Arc::clone(&self.cache);
        let _ = tokio::task::spawn_blocking(move || {
            cache.remove_key(&key);
        })
        .await;
        self.get_or_fetch(track).await
    }
}

fn summarize_record(record: LrclibRecord) -> LyricsCandidateSummary {
    let has_synced = record
        .synced_lyrics
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());

    let preview_line = if let Some(synced) = record.synced_lyrics.as_deref() {
        parse_lrc(synced)
            .into_iter()
            .find(|l| !l.text.trim().is_empty())
            .map(|l| l.text)
    } else {
        record
            .plain_lyrics
            .as_deref()
            .and_then(|p| p.lines().find(|l| !l.trim().is_empty()))
            .map(|l| l.trim().to_string())
    };

    LyricsCandidateSummary {
        id: record.id,
        track_name: record.track_name.unwrap_or_default(),
        artist_name: record.artist_name.unwrap_or_default(),
        album_name: record.album_name.filter(|s| !s.trim().is_empty()),
        duration_sec: record.duration.map(|d| d.round().max(0.0) as u64),
        has_synced,
        instrumental: record.instrumental,
        preview_line,
    }
}

fn record_to_payload(
    track_key: &str,
    record: LrclibRecord,
    source: Option<String>,
    manual_override: bool,
) -> LyricsPayload {
    if record.instrumental {
        return LyricsPayload {
            track_key: track_key.to_string(),
            status: LyricsStatus::Instrumental,
            lines: Vec::new(),
            plain_lyrics: None,
            source,
            error: None,
            manual_override,
            track_offset_ms: 0,
        };
    }

    if let Some(synced) = record.synced_lyrics.as_deref().filter(|s| !s.trim().is_empty()) {
        let lines = parse_lrc(synced);
        if !lines.is_empty() {
            return LyricsPayload {
                track_key: track_key.to_string(),
                status: LyricsStatus::Synced,
                lines,
                plain_lyrics: record.plain_lyrics,
                source,
                error: None,
                manual_override,
                track_offset_ms: 0,
            };
        }
    }

    if let Some(plain) = record.plain_lyrics.filter(|s| !s.trim().is_empty()) {
        return LyricsPayload {
            track_key: track_key.to_string(),
            status: LyricsStatus::Plain,
            lines: Vec::new(),
            plain_lyrics: Some(plain),
            source,
            error: None,
            manual_override,
            track_offset_ms: 0,
        };
    }

    LyricsPayload {
        track_key: track_key.to_string(),
        status: LyricsStatus::NotFound,
        lines: Vec::new(),
        plain_lyrics: None,
        source,
        error: None,
        manual_override,
        track_offset_ms: 0,
    }
}
