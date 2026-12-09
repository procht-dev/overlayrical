use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use super::{lrclib::extract_primary_artist, LyricsPayload, LyricsStatus};

/// 24-hour TTL for cached `NotFound` results so unindexed tracks are not re-queried on pause/resume.
pub const NEGATIVE_CACHE_TTL_SECS: u64 = 24 * 60 * 60;

/// Maximum number of full lyric payloads retained in RAM at once (LRU eviction beyond this).
pub const MAX_MEMORY_ENTRIES: usize = 64;

/// Tolerance when matching cached offline songs whose SMTC duration differs slightly.
const OFFLINE_DURATION_TOLERANCE_SECS: u64 = 4;

const INDEX_FILE_NAME: &str = "index.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CachedEntry {
    cached_at_secs: u64,
    is_negative: bool,
    #[serde(default)]
    manual_override: bool,
    #[serde(default)]
    artist: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    duration_sec: u64,
    payload: LyricsPayload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndexRecord {
    key: String,
    artist: String,
    title: String,
    duration_sec: u64,
    manual_override: bool,
    is_negative: bool,
    cached_at_secs: u64,
}

#[derive(Default)]
struct LruMemory {
    map: HashMap<String, CachedEntry>,
    order: VecDeque<String>,
    capacity: usize,
}

impl LruMemory {
    fn with_capacity(capacity: usize) -> Self {
        Self {
            map: HashMap::with_capacity(capacity),
            order: VecDeque::with_capacity(capacity),
            capacity: capacity.max(1),
        }
    }

    fn get(&mut self, key: &str) -> Option<CachedEntry> {
        let entry = self.map.get(key)?.clone();
        self.touch(key);
        Some(entry)
    }

    fn insert(&mut self, key: String, entry: CachedEntry) {
        if self.map.contains_key(&key) {
            self.map.insert(key.clone(), entry);
            self.touch(&key);
            return;
        }

        if self.map.len() >= self.capacity {
            while let Some(oldest) = self.order.pop_front() {
                if self.map.remove(&oldest).is_some() {
                    break;
                }
            }
        }

        self.order.push_back(key.clone());
        self.map.insert(key, entry);
    }

    fn remove(&mut self, key: &str) {
        if self.map.remove(key).is_some() {
            self.order.retain(|k| k != key);
        }
    }

    fn touch(&mut self, key: &str) {
        self.order.retain(|k| k != key);
        self.order.push_back(key.to_string());
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.map.len()
    }
}

struct TrackIndex {
    entries: HashMap<String, IndexRecord>,
    by_track: HashMap<(String, String), Vec<String>>,
}

impl TrackIndex {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            by_track: HashMap::new(),
        }
    }

    fn upsert(&mut self, rec: IndexRecord) {
        if !rec.artist.is_empty() && !rec.title.is_empty() {
            let pair = (
                rec.artist.trim().to_lowercase(),
                rec.title.trim().to_lowercase(),
            );
            let list = self.by_track.entry(pair).or_default();
            if !list.iter().any(|k| k == &rec.key) {
                list.push(rec.key.clone());
            }
        }
        self.entries.insert(rec.key.clone(), rec);
    }

    fn remove(&mut self, key: &str) {
        if let Some(removed) = self.entries.remove(key) {
            let pair = (
                removed.artist.trim().to_lowercase(),
                removed.title.trim().to_lowercase(),
            );
            if let Some(list) = self.by_track.get_mut(&pair) {
                list.retain(|k| k != key);
                if list.is_empty() {
                    self.by_track.remove(&pair);
                }
            }
        }
    }
}

/// Two-tier lyrics cache: bounded 64-entry LRU in RAM + persistent `<hash>.json` files
/// on disk indexed by a single lightweight `index.json` manifest.
pub struct LyricsCache {
    memory: Mutex<LruMemory>,
    index: Mutex<TrackIndex>,
    disk_dir: Option<PathBuf>,
}

impl LyricsCache {
    pub fn new(disk_dir: Option<PathBuf>) -> Self {
        Self::with_capacity(disk_dir, MAX_MEMORY_ENTRIES)
    }

    fn with_capacity(disk_dir: Option<PathBuf>, capacity: usize) -> Self {
        let mut index = TrackIndex::new();

        if let Some(ref dir) = disk_dir {
            let _ = fs::create_dir_all(dir);
            let now = now_unix_secs();
            let index_path = dir.join(INDEX_FILE_NAME);

            if let Ok(bytes) = fs::read(&index_path) {
                if let Ok(records) = serde_json::from_slice::<Vec<IndexRecord>>(&bytes) {
                    let mut pruned = false;
                    for rec in records {
                        if is_record_expired(&rec, now) {
                            let _ = fs::remove_file(entry_path_for(dir, &rec.key));
                            pruned = true;
                        } else {
                            index.upsert(rec);
                        }
                    }
                    if pruned {
                        Self::save_index_to_disk(dir, &index);
                    }
                }
            } else {
                // One-time migration from legacy per-file cache without index.json.
                Self::rebuild_index_from_dir(dir, &mut index, now);
                Self::save_index_to_disk(dir, &index);
            }
        }

        Self {
            memory: Mutex::new(LruMemory::with_capacity(capacity)),
            index: Mutex::new(index),
            disk_dir,
        }
    }

    fn rebuild_index_from_dir(dir: &Path, index: &mut TrackIndex, now: u64) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for dir_entry in entries.flatten() {
            let path = dir_entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if path.file_name().and_then(|n| n.to_str()) == Some(INDEX_FILE_NAME) {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            let Ok(entry) = serde_json::from_slice::<CachedEntry>(&bytes) else {
                continue;
            };
            if is_entry_expired(&entry, now) {
                let _ = fs::remove_file(&path);
                continue;
            }
            let key = if entry.payload.track_key.is_empty() {
                Self::build_key(&entry.artist, &entry.title, Some(entry.duration_sec))
            } else {
                entry.payload.track_key.clone()
            };
            index.upsert(IndexRecord {
                key,
                artist: entry.artist,
                title: entry.title,
                duration_sec: entry.duration_sec,
                manual_override: entry.manual_override,
                is_negative: entry.is_negative,
                cached_at_secs: entry.cached_at_secs,
            });
        }
    }

    fn save_index_to_disk(dir: &Path, index: &TrackIndex) {
        let records: Vec<&IndexRecord> = index.entries.values().collect();
        if let Ok(json) = serde_json::to_vec(&records) {
            let _ = fs::write(dir.join(INDEX_FILE_NAME), json);
        }
    }

    /// Computes a deterministic cache key from artist, track title, and duration in seconds.
    pub fn build_key(artist: &str, track: &str, duration_sec: Option<u64>) -> String {
        format!(
            "{}::{}::{}",
            artist.trim().to_lowercase(),
            track.trim().to_lowercase(),
            duration_sec.unwrap_or(0)
        )
    }

    /// Looks up cached lyrics by exact key first, then falls back to `(artist, title)` match
    /// (for offline/downloaded playback where SMTC duration may be `0` or off by a few seconds).
    pub fn get_for_track(
        &self,
        artist: &str,
        title: &str,
        duration_sec: Option<u64>,
    ) -> Option<LyricsPayload> {
        let exact_key = Self::build_key(artist, title, duration_sec);
        if let Some(hit) = self.get(&exact_key) {
            return Some(hit);
        }

        let target_dur = duration_sec.unwrap_or(0);
        let fallback_key = self.find_fallback_key(artist, title, target_dur)?;
        self.get(&fallback_key)
    }

    /// Looks up a cached payload by exact key from bounded RAM LRU or disk.
    pub fn get(&self, key: &str) -> Option<LyricsPayload> {
        let now = now_unix_secs();

        if let Some(entry) = self
            .memory
            .lock()
            .expect("cache mutex poisoned")
            .get(key)
        {
            if !is_entry_expired(&entry, now) {
                return Some(with_cache_source(entry.payload, entry.manual_override));
            }
        }

        let path = self.entry_path(key)?;
        let bytes = fs::read(&path).ok()?;
        let entry: CachedEntry = serde_json::from_slice(&bytes).ok()?;
        if is_entry_expired(&entry, now) {
            let _ = fs::remove_file(&path);
            let mut idx = self.index.lock().expect("index mutex poisoned");
            idx.remove(key);
            if let Some(ref dir) = self.disk_dir {
                Self::save_index_to_disk(dir, &idx);
            }
            return None;
        }

        self.memory
            .lock()
            .expect("cache mutex poisoned")
            .insert(key.to_string(), entry.clone());

        Some(with_cache_source(entry.payload, entry.manual_override))
    }

    /// Stores a payload in bounded RAM LRU and persists it + `index.json` to disk.
    pub fn insert(
        &self,
        key: &str,
        artist: &str,
        title: &str,
        duration_sec: u64,
        payload: &LyricsPayload,
        is_negative: bool,
        manual_override: bool,
    ) {
        let cached_at_secs = now_unix_secs();
        let clean_artist = artist.trim().to_string();
        let clean_title = title.trim().to_string();

        let entry = CachedEntry {
            cached_at_secs,
            is_negative,
            manual_override,
            artist: clean_artist.clone(),
            title: clean_title.clone(),
            duration_sec,
            payload: payload.clone(),
        };

        self.memory
            .lock()
            .expect("cache mutex poisoned")
            .insert(key.to_string(), entry.clone());

        if let Some(path) = self.entry_path(key) {
            if let Ok(json) = serde_json::to_vec(&entry) {
                let _ = fs::write(path, json);
            }
        }

        let mut idx = self.index.lock().expect("index mutex poisoned");
        idx.upsert(IndexRecord {
            key: key.to_string(),
            artist: clean_artist,
            title: clean_title,
            duration_sec,
            manual_override,
            is_negative,
            cached_at_secs,
        });
        if let Some(ref dir) = self.disk_dir {
            Self::save_index_to_disk(dir, &idx);
        }
    }

    /// Removes cached entries for a track (e.g., when clearing a manual override).
    pub fn remove_key(&self, key: &str) {
        self.memory
            .lock()
            .expect("cache mutex poisoned")
            .remove(key);
        if let Some(path) = self.entry_path(key) {
            let _ = fs::remove_file(path);
        }
        let mut idx = self.index.lock().expect("index mutex poisoned");
        idx.remove(key);
        if let Some(ref dir) = self.disk_dir {
            Self::save_index_to_disk(dir, &idx);
        }
    }

    fn find_fallback_key(&self, artist: &str, title: &str, target_dur: u64) -> Option<String> {
        let idx = self.index.lock().expect("index mutex poisoned");
        let norm_title = title.trim().to_lowercase();
        let keys = idx
            .by_track
            .get(&(artist.trim().to_lowercase(), norm_title.clone()))
            .or_else(|| {
                let primary = extract_primary_artist(artist).trim().to_lowercase();
                idx.by_track.get(&(primary, norm_title))
            })?;

        keys.iter()
            .filter_map(|k| idx.entries.get(k))
            .filter(|rec| !rec.is_negative)
            .filter(|rec| {
                target_dur == 0
                    || rec.duration_sec == 0
                    || target_dur.abs_diff(rec.duration_sec) <= OFFLINE_DURATION_TOLERANCE_SECS
            })
            .min_by_key(|rec| {
                let override_rank = if rec.manual_override { 0u8 } else { 1u8 };
                let diff = if target_dur == 0 || rec.duration_sec == 0 {
                    0
                } else {
                    target_dur.abs_diff(rec.duration_sec)
                };
                (override_rank, diff)
            })
            .map(|rec| rec.key.clone())
    }

    fn entry_path(&self, key: &str) -> Option<PathBuf> {
        let dir = self.disk_dir.as_ref()?;
        Some(entry_path_for(dir, key))
    }
}

fn entry_path_for(dir: &Path, key: &str) -> PathBuf {
    dir.join(format!("{:016x}.json", fnv1a_64(key.as_bytes())))
}

fn with_cache_source(mut payload: LyricsPayload, manual_override: bool) -> LyricsPayload {
    payload.manual_override = manual_override;
    if manual_override {
        payload.source = Some("manual-cache".to_string());
    } else if payload.status != LyricsStatus::NotFound {
        payload.source = Some("cache".to_string());
    }
    payload
}

fn is_entry_expired(entry: &CachedEntry, now_secs: u64) -> bool {
    !entry.manual_override
        && entry.is_negative
        && now_secs.saturating_sub(entry.cached_at_secs) >= NEGATIVE_CACHE_TTL_SECS
}

fn is_record_expired(rec: &IndexRecord, now_secs: u64) -> bool {
    !rec.manual_override
        && rec.is_negative
        && now_secs.saturating_sub(rec.cached_at_secs) >= NEGATIVE_CACHE_TTL_SECS
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Deterministic 64-bit FNV-1a hash for safe cross-platform cache filenames.
fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_payload(key: &str) -> LyricsPayload {
        LyricsPayload {
            track_key: key.to_string(),
            status: LyricsStatus::Synced,
            lines: vec![],
            plain_lyrics: None,
            source: Some("lrclib-get".to_string()),
            error: None,
            manual_override: false,
        }
    }

    #[test]
    fn normalizes_cache_keys() {
        assert_eq!(
            LyricsCache::build_key("  Frank Ocean", "Nights ", Some(307)),
            LyricsCache::build_key("frank ocean", "nights", Some(307))
        );
    }

    #[test]
    fn round_trips_through_index_and_offline_duration_fallback() {
        let temp_dir = std::env::temp_dir().join(format!(
            "overlayrical_cache_test_{}_{}",
            std::process::id(),
            now_unix_secs()
        ));
        let key = LyricsCache::build_key("Artist", "Song", Some(180));
        let payload = sample_payload(&key);

        {
            let cache = LyricsCache::new(Some(temp_dir.clone()));
            cache.insert(&key, "Artist", "Song", 180, &payload, false, false);
        }

        // Fresh cache instance loads index.json and resolves ±2s or 0 duration offline from disk.
        let fresh_cache = LyricsCache::new(Some(temp_dir.clone()));
        assert!(temp_dir.join(INDEX_FILE_NAME).exists());

        let loaded = fresh_cache
            .get_for_track("Artist", "Song", Some(182))
            .expect("offline duration fallback hit");
        assert_eq!(loaded.status, LyricsStatus::Synced);
        assert_eq!(loaded.source.as_deref(), Some("cache"));

        let loaded_zero = fresh_cache
            .get_for_track("Artist", "Song", None)
            .expect("offline zero duration hit");
        assert_eq!(loaded_zero.status, LyricsStatus::Synced);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn evicts_ram_beyond_lru_capacity_while_preserving_disk_reads() {
        let temp_dir = std::env::temp_dir().join(format!(
            "overlayrical_lru_test_{}_{}",
            std::process::id(),
            now_unix_secs()
        ));
        let cache = LyricsCache::with_capacity(Some(temp_dir.clone()), 4);

        for i in 0..8u64 {
            let title = format!("Song {i}");
            let key = LyricsCache::build_key("Artist", &title, Some(180 + i));
            cache.insert(
                &key,
                "Artist",
                &title,
                180 + i,
                &sample_payload(&key),
                false,
                false,
            );
        }

        assert_eq!(cache.memory.lock().unwrap().len(), 4);

        // Oldest entry (Song 0) was evicted from RAM LRU, but still loads cleanly from disk.
        let oldest = cache
            .get_for_track("Artist", "Song 0", Some(180))
            .expect("disk fallback for evicted LRU entry");
        assert_eq!(oldest.status, LyricsStatus::Synced);
        assert_eq!(cache.memory.lock().unwrap().len(), 4);

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
