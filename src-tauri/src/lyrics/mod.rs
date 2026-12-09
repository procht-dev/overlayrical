pub mod cache;
pub mod lrclib;
pub mod parser;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use self::{
    cache::LyricsCache,
    lrclib::{extract_primary_artist, LrclibClient, LrclibRecord},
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
        }
    }
}

/// High-level lyrics service combining memory/disk cache, LRCLIB HTTP client, and LRC parser.
pub struct LyricsService {
    client: LrclibClient,
    cache: LyricsCache,
}

impl LyricsService {
    pub fn new(cache_dir: Option<PathBuf>) -> Self {
        Self {
            client: LrclibClient::new(),
            cache: LyricsCache::new(cache_dir),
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

        if let Some(cached) = self
            .cache
            .get_for_track(&track.artist, &track.title, duration_sec)
        {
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
                    self.cache.insert(
                        &key,
                        &track.artist,
                        &track.title,
                        duration_sec.unwrap_or(0),
                        &payload,
                        false,
                        false,
                    );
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
                    };
                    self.cache.insert(
                        &key,
                        &track.artist,
                        &track.title,
                        duration_sec.unwrap_or(0),
                        &payload,
                        true,
                        false,
                    );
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
            let primary = extract_primary_artist(&t.artist);
            let mut list = self
                .client
                .search_candidates(Some(primary), Some(&t.title), None)
                .await?;
            if list.is_empty() {
                let free = format!("{primary} {}", t.title);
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

    /// Clears the cached override for `track` and re-fetches automatically.
    pub async fn clear_override(&self, track: &TrackInfo) -> LyricsPayload {
        let duration_sec = Self::track_duration_sec(track);
        let key = LyricsCache::build_key(&track.artist, &track.title, duration_sec);
        self.cache.remove_key(&key);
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
    }
}
