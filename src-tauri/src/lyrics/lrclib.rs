use reqwest::{Client, StatusCode};
use serde::Deserialize;
use std::time::Duration;

const LRCLIB_BASE_URL: &str = "https://lrclib.net";
const USER_AGENT: &str = concat!(
    "Overlayrical/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/procht-dev/overlayrical)"
);

const VARIANT_KEYWORDS: &[&str] = &[
    "remix",
    "live",
    "karaoke",
    "cover",
    "sped up",
    "speed up",
    "slowed",
    "reverb",
    "8d",
    "nightcore",
    "acoustic",
    "tribute",
    "lofi",
    "lo-fi",
    "8-bit",
];

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LrclibRecord {
    pub id: u64,
    pub track_name: Option<String>,
    pub artist_name: Option<String>,
    pub album_name: Option<String>,
    pub duration: Option<f64>,
    #[serde(default)]
    pub instrumental: bool,
    pub plain_lyrics: Option<String>,
    pub synced_lyrics: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FetchOutcome {
    pub record: Option<LrclibRecord>,
    pub source: Option<&'static str>,
}

/// HTTP client for LRCLIB (`/api/get`, `/api/get/{id}`, and `/api/search`).
pub struct LrclibClient {
    http: Client,
    base_url: String,
}

impl Default for LrclibClient {
    fn default() -> Self {
        Self::new()
    }
}

impl LrclibClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|err| {
                eprintln!("[overlayrical] reqwest client builder warning: {err}");
                Client::new()
            });
        Self {
            http,
            base_url: LRCLIB_BASE_URL.to_string(),
        }
    }

    async fn try_get_exact(
        &self,
        artist: &str,
        track: &str,
        album: Option<&str>,
        duration_sec: Option<u64>,
    ) -> Result<Option<LrclibRecord>, String> {
        let mut params: Vec<(&str, String)> = vec![
            ("track_name", track.trim().to_string()),
            ("artist_name", artist.trim().to_string()),
        ];
        if let Some(alb) = album.map(str::trim).filter(|s| !s.is_empty()) {
            params.push(("album_name", alb.to_string()));
        }
        if let Some(dur) = duration_sec.filter(|&d| d > 0) {
            params.push(("duration", dur.to_string()));
        }

        let get_url = format!("{}/api/get", self.base_url);
        let resp = self
            .http
            .get(&get_url)
            .query(&params)
            .send()
            .await
            .map_err(|e| format!("LRCLIB /api/get request failed: {e}"))?;

        match resp.status() {
            StatusCode::OK => {
                let record = resp
                    .json::<LrclibRecord>()
                    .await
                    .map_err(|e| format!("LRCLIB /api/get decode failed: {e}"))?;
                Ok(Some(record))
            }
            StatusCode::NOT_FOUND => Ok(None),
            status => Err(format!("LRCLIB /api/get returned HTTP {status}")),
        }
    }

    /// Queries `/api/get` (retrying without album name and with primary artist on 404),
    /// cleaning YouTube/YouTube Music suffixes first, then falls back to `/api/search`.
    ///
    /// Returns immediately when `/api/get` yields synced lyrics or an instrumental flag;
    /// if `/api/get` returns only plain unsynced lyrics, retains it as a fallback and still
    /// checks `/api/search` so a synced edition (e.g., standard vs. Deluxe album) wins.
    pub async fn fetch_lyrics(
        &self,
        artist: &str,
        track: &str,
        album: Option<&str>,
        duration_sec: Option<u64>,
    ) -> Result<FetchOutcome, String> {
        let (clean_artist, clean_track) = clean_media_metadata(artist, track);
        let artist = clean_artist.as_str();
        let track = clean_track.as_str();
        let mut plain_fallback: Option<LrclibRecord> = None;

        if let Some(record) = self.try_get_exact(artist, track, album, duration_sec).await? {
            if is_synced_or_instrumental(&record) {
                return Ok(FetchOutcome {
                    record: Some(record),
                    source: Some("lrclib-get"),
                });
            }
            if has_plain_lyrics(&record) {
                plain_fallback = Some(record);
            }
        }

        // Spotify SMTC album names often differ from LRCLIB (e.g. Deluxe / missing); retry without album.
        if album.is_some_and(|a| !a.trim().is_empty()) {
            match self.try_get_exact(artist, track, None, duration_sec).await {
                Ok(Some(record)) => {
                    if is_synced_or_instrumental(&record) {
                        return Ok(FetchOutcome {
                            record: Some(record),
                            source: Some("lrclib-get"),
                        });
                    }
                    if plain_fallback.is_none() && has_plain_lyrics(&record) {
                        plain_fallback = Some(record);
                    }
                }
                Ok(None) => {}
                Err(_) if plain_fallback.is_some() => {}
                Err(err) => return Err(err),
            }
        }

        // Spotify SMTC joins multiple artists ("Artist A, Artist B"); retry primary artist.
        let primary = extract_primary_artist(artist);
        if !primary.eq_ignore_ascii_case(artist.trim()) && !primary.is_empty() {
            match self.try_get_exact(primary, track, None, duration_sec).await {
                Ok(Some(record)) => {
                    if is_synced_or_instrumental(&record) {
                        return Ok(FetchOutcome {
                            record: Some(record),
                            source: Some("lrclib-get"),
                        });
                    }
                    if plain_fallback.is_none() && has_plain_lyrics(&record) {
                        plain_fallback = Some(record);
                    }
                }
                Ok(None) => {}
                Err(_) if plain_fallback.is_some() => {}
                Err(err) => return Err(err),
            }
        }

        let candidates = match self.search_candidates(Some(primary), Some(track), None).await {
            Ok(list) => list,
            Err(_) if plain_fallback.is_some() => {
                return Ok(resolve_exact_or_search(plain_fallback, None));
            }
            Err(err) => return Err(err),
        };

        let candidates = if candidates.is_empty() {
            let free = format!("{primary} {track}");
            match self.search_candidates(None, None, Some(&free)).await {
                Ok(list) => list,
                Err(_) if plain_fallback.is_some() => {
                    return Ok(resolve_exact_or_search(plain_fallback, None));
                }
                Err(err) => return Err(err),
            }
        } else {
            candidates
        };

        let best = select_best_match_for_query(candidates, artist, track, album, duration_sec);
        Ok(resolve_exact_or_search(plain_fallback, best))
    }

    /// Searches LRCLIB candidates by structured `(artist, track)` or free-form `q`.
    pub async fn search_candidates(
        &self,
        artist: Option<&str>,
        track: Option<&str>,
        free_query: Option<&str>,
    ) -> Result<Vec<LrclibRecord>, String> {
        let search_url = format!("{}/api/search", self.base_url);
        let mut params: Vec<(&str, String)> = Vec::new();

        if let Some(q) = free_query.map(str::trim).filter(|s| !s.is_empty()) {
            params.push(("q", q.to_string()));
        } else {
            if let Some(t) = track.map(str::trim).filter(|s| !s.is_empty()) {
                params.push(("track_name", t.to_string()));
            }
            if let Some(a) = artist.map(str::trim).filter(|s| !s.is_empty()) {
                params.push(("artist_name", a.to_string()));
            }
        }

        if params.is_empty() {
            return Ok(Vec::new());
        }

        let resp = self
            .http
            .get(&search_url)
            .query(&params)
            .send()
            .await
            .map_err(|e| format!("LRCLIB /api/search request failed: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("LRCLIB /api/search returned HTTP {}", resp.status()));
        }

        resp.json::<Vec<LrclibRecord>>()
            .await
            .map_err(|e| format!("LRCLIB /api/search decode failed: {e}"))
    }

    /// Fetches a specific LRCLIB record by ID (used when the user picks a candidate manually).
    pub async fn fetch_by_id(&self, id: u64) -> Result<LrclibRecord, String> {
        let url = format!("{}/api/get/{id}", self.base_url);
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("LRCLIB /api/get/{id} failed: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("LRCLIB /api/get/{id} returned HTTP {}", resp.status()));
        }

        resp.json::<LrclibRecord>()
            .await
            .map_err(|e| format!("LRCLIB /api/get/{id} decode failed: {e}"))
    }
}

fn has_synced_lyrics(record: &LrclibRecord) -> bool {
    record
        .synced_lyrics
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
}

fn has_plain_lyrics(record: &LrclibRecord) -> bool {
    record
        .plain_lyrics
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
}

fn is_synced_or_instrumental(record: &LrclibRecord) -> bool {
    has_synced_lyrics(record) || record.instrumental
}

/// Chooses between a plain-only `/api/get` exact match and the best `/api/search` candidate,
/// upgrading to `/api/search` whenever it yields synced or instrumental lyrics.
fn resolve_exact_or_search(
    plain_fallback: Option<LrclibRecord>,
    search_best: Option<LrclibRecord>,
) -> FetchOutcome {
    let valid_fallback = plain_fallback.filter(|r| is_synced_or_instrumental(r) || has_plain_lyrics(r));
    if let Some(best) = search_best {
        if is_synced_or_instrumental(&best) || valid_fallback.is_none() {
            return FetchOutcome {
                record: Some(best),
                source: Some("lrclib-search"),
            };
        }
    }
    FetchOutcome {
        source: valid_fallback.as_ref().map(|_| "lrclib-get"),
        record: valid_fallback,
    }
}

/// Cleans browser/YouTube Music SMTC noise (`" - Topic"` artist suffix,
/// `"(Official Music Video)"`, `"[MV]"`, `"(Lyrics)"`, etc.) before LRCLIB queries.
pub fn clean_media_metadata(artist: &str, title: &str) -> (String, String) {
    let mut clean_artist = artist.trim().to_string();
    for suffix in [" - Topic", " - topic", " VEVO", "VEVO"] {
        if clean_artist.ends_with(suffix) && clean_artist.len() > suffix.len() {
            clean_artist = clean_artist[..clean_artist.len() - suffix.len()]
                .trim()
                .to_string();
        }
    }

    let mut clean_title = title.trim().to_string();
    for suffix in [" - YouTube Music", " - YouTube"] {
        if clean_title.ends_with(suffix) && clean_title.len() > suffix.len() {
            clean_title = clean_title[..clean_title.len() - suffix.len()]
                .trim()
                .to_string();
        }
    }

    // Strip trailing bracketed/parenthetical video descriptors like (Official Music Video) / [Lyrics].
    let noise_markers = [
        "official music video",
        "official video",
        "official audio",
        "official lyric video",
        "official visualizer",
        "lyric video",
        "lyrics",
        "music video",
        "official mv",
        "mv",
        "hd",
        "4k",
    ];

    loop {
        let trimmed = clean_title.trim_end();
        let stripped = strip_trailing_noise_group(trimmed, '(', ')', &noise_markers)
            .or_else(|| strip_trailing_noise_group(trimmed, '[', ']', &noise_markers));
        match stripped {
            Some(next) if !next.is_empty() => clean_title = next,
            _ => break,
        }
    }

    (clean_artist, clean_title)
}

fn strip_trailing_noise_group(
    s: &str,
    open: char,
    close: char,
    markers: &[&str],
) -> Option<String> {
    if !s.ends_with(close) {
        return None;
    }
    let open_idx = s.rfind(open)?;
    if open_idx == 0 {
        return None;
    }
    let inside = s[open_idx + open.len_utf8()..s.len() - close.len_utf8()]
        .trim()
        .to_lowercase();
    if markers.iter().any(|m| inside == *m || inside.contains(m)) {
        Some(s[..open_idx].trim().to_string())
    } else {
        None
    }
}

/// Extracts the primary artist from multi-artist strings like `"Artist A, Artist B"` or `"Artist A feat. B"`.
/// Matches pure-ASCII separators directly against UTF-8 bytes so Unicode case expansion
/// (e.g., Turkish `'İ'` -> `"i\u{0307}"`) never shifts slice offsets or panics on char boundaries.
pub fn extract_primary_artist(artist: &str) -> &str {
    let trimmed = artist.trim();
    let bytes = trimmed.as_bytes();
    let mut earliest: Option<usize> = None;

    for sep in [",", ";", " feat.", " ft.", " featuring ", " & ", " x "] {
        let sep_bytes = sep.as_bytes();
        if bytes.len() < sep_bytes.len() {
            continue;
        }
        let limit = earliest
            .unwrap_or(bytes.len())
            .min(bytes.len() - sep_bytes.len() + 1);
        for i in 0..limit {
            if bytes[i..i + sep_bytes.len()].eq_ignore_ascii_case(sep_bytes) {
                earliest = Some(i);
                break;
            }
        }
    }

    match earliest {
        Some(idx) if idx > 0 => trimmed[..idx].trim(),
        _ => trimmed,
    }
}

/// Matches a lowercase keyword on alphanumeric word boundaries so studio titles/albums
/// like `"Discovery"`, `"Recovery"`, or `"Alive"` never trip `"cover"` / `"live"` penalties.
fn contains_keyword_boundary(haystack: &str, keyword: &str) -> bool {
    if keyword.is_empty() || haystack.len() < keyword.len() {
        return false;
    }
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(keyword) {
        let idx = start + rel;
        let end = idx + keyword.len();
        let before_ok = haystack[..idx]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let after_ok = haystack[end..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        if before_ok && after_ok {
            return true;
        }
        start = haystack[idx..]
            .chars()
            .next()
            .map_or(haystack.len(), |c| idx + c.len_utf8());
    }
    false
}

/// Normalizes text for fuzzy comparison (lowercase, collapses punctuation/whitespace).
fn normalize_text(input: &str) -> String {
    input
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Strips trailing parenthetical/bracketed/dash edition info (e.g., `(Remastered 2011)`, `- Single`).
fn strip_edition_suffix(input: &str) -> String {
    let mut s = input.trim().to_string();
    for open in ['(', '['] {
        if let Some(idx) = s.find(open) {
            if idx > 0 {
                s = s[..idx].trim().to_string();
            }
        }
    }
    if let Some(idx) = s.find(" - ") {
        if idx > 0 {
            s = s[..idx].trim().to_string();
        }
    }
    normalize_text(&s)
}

struct PreparedTarget {
    norm_title: String,
    base_title: String,
    norm_artist: String,
    primary_artist: String,
    norm_album: Option<String>,
    combined_lower: String,
    duration_sec: Option<f64>,
}

/// Selects the best LRCLIB search candidate considering title, artist, edition/variant
/// penalties (`remix`, `live`, `cover`, `karaoke`, etc.), album match, lyrics tier, and duration.
pub fn select_best_match_for_query(
    candidates: Vec<LrclibRecord>,
    target_artist: &str,
    target_track: &str,
    target_album: Option<&str>,
    target_duration_sec: Option<u64>,
) -> Option<LrclibRecord> {
    if candidates.is_empty() {
        return None;
    }

    let prepared = PreparedTarget {
        norm_title: normalize_text(target_track),
        base_title: strip_edition_suffix(target_track),
        norm_artist: normalize_text(target_artist),
        primary_artist: normalize_text(extract_primary_artist(target_artist)),
        norm_album: target_album.map(normalize_text).filter(|s| !s.is_empty()),
        combined_lower: format!(
            "{} {}",
            target_track.to_lowercase(),
            target_album.unwrap_or("").to_lowercase()
        ),
        duration_sec: target_duration_sec.filter(|&d| d > 0).map(|d| d as f64),
    };

    candidates
        .into_iter()
        .filter(|c| {
            c.synced_lyrics.as_deref().is_some_and(|s| !s.trim().is_empty())
                || c.plain_lyrics.as_deref().is_some_and(|s| !s.trim().is_empty())
                || c.instrumental
        })
        .filter(|c| match (prepared.duration_sec, c.duration) {
            (Some(t), Some(d)) => (t - d).abs() <= 15.0,
            _ => true,
        })
        .filter_map(|c| {
            let score = score_candidate(&c, &prepared);
            // Reject candidates where both title and artist clearly mismatch.
            if score.0 >= 45 {
                None
            } else {
                Some((score, c))
            }
        })
        .min_by(|(sa, _), (sb, _)| sa.cmp(sb))
        .map(|(_, c)| c)
}

/// Convenience helper ranking candidates primarily by synced tier and duration (used in tests / fallback).
#[cfg(test)]
pub fn select_best_match(
    candidates: Vec<LrclibRecord>,
    target_duration_sec: Option<u64>,
) -> Option<LrclibRecord> {
    select_best_match_for_query(candidates, "Artist", "Test", None, target_duration_sec)
}

fn score_candidate(record: &LrclibRecord, target: &PreparedTarget) -> (u32, u8, u64, u32) {
    let cand_title = record.track_name.as_deref().unwrap_or("");
    let cand_artist = record.artist_name.as_deref().unwrap_or("");
    let cand_album = record.album_name.as_deref().unwrap_or("");

    let norm_c_title = normalize_text(cand_title);
    let base_c_title = strip_edition_suffix(cand_title);

    let title_penalty = if norm_c_title.is_empty() {
        30
    } else if target.norm_title == norm_c_title {
        0
    } else if !target.base_title.is_empty() && target.base_title == base_c_title {
        2
    } else if !target.base_title.is_empty()
        && (norm_c_title.contains(&target.base_title) || target.base_title.contains(&norm_c_title))
    {
        7
    } else {
        30
    };

    let norm_c_artist = normalize_text(cand_artist);
    let primary_c_artist = normalize_text(extract_primary_artist(cand_artist));

    let artist_penalty = if norm_c_artist.is_empty() {
        35
    } else if target.norm_artist == norm_c_artist {
        0
    } else if !target.primary_artist.is_empty()
        && (target.primary_artist == primary_c_artist
            || norm_c_artist.contains(&target.primary_artist)
            || target.primary_artist.contains(&norm_c_artist))
    {
        2
    } else {
        35
    };

    // Penalize unwanted remix/live/karaoke/cover/sped-up versions unless the playing track asks for them.
    let cand_combined = format!(
        "{} {}",
        cand_title.to_lowercase(),
        cand_album.to_lowercase()
    );
    let variant_penalty = if VARIANT_KEYWORDS.iter().any(|kw| {
        contains_keyword_boundary(&cand_combined, kw)
            && !contains_keyword_boundary(&target.combined_lower, kw)
    }) {
        25
    } else {
        0
    };

    let album_penalty = match target.norm_album.as_deref() {
        Some(t_alb) if normalize_text(cand_album) == t_alb => 0,
        Some(_) => 1,
        None => 0,
    };

    let tier = if has_synced_lyrics(record) {
        0
    } else if record.instrumental {
        1
    } else {
        2
    };

    let dur_diff_ms = match (target.duration_sec, record.duration) {
        (Some(t), Some(d)) => ((t - d).abs() * 1000.0).round() as u64,
        _ => 5_000,
    };

    // Keep major mismatches (wrong title/artist/unwanted variant) above `tier` so a live/remix
    // never beats a studio match, while ranking `tier` (Synced > Instrumental > Plain) ahead of
    // minor album or edition-suffix diffs (e.g., Standard vs. Deluxe / Remastered).
    let major_penalty = if title_penalty >= 7 { title_penalty } else { 0 }
        + if artist_penalty >= 35 {
            artist_penalty
        } else {
            0
        }
        + variant_penalty;
    let minor_penalty = if title_penalty < 7 { title_penalty } else { 0 }
        + if artist_penalty < 35 {
            artist_penalty
        } else {
            0
        }
        + album_penalty;

    (major_penalty, tier, dur_diff_ms, minor_penalty)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::too_many_arguments)]
    fn make_record(
        id: u64,
        track: &str,
        artist: &str,
        album: Option<&str>,
        duration: Option<f64>,
        synced: Option<&str>,
        plain: Option<&str>,
        instrumental: bool,
    ) -> LrclibRecord {
        LrclibRecord {
            id,
            track_name: Some(track.to_string()),
            artist_name: Some(artist.to_string()),
            album_name: album.map(str::to_string),
            duration,
            instrumental,
            plain_lyrics: plain.map(str::to_string),
            synced_lyrics: synced.map(str::to_string),
        }
    }

    #[test]
    fn prefers_synced_and_closest_duration() {
        let candidates = vec![
            make_record(1, "Test", "Artist", None, Some(200.0), None, Some("plain exact"), false),
            make_record(2, "Test", "Artist", None, Some(204.0), Some("[00:01.00]farther"), None, false),
            make_record(3, "Test", "Artist", None, Some(200.5), Some("[00:01.00]closer"), None, false),
        ];
        let picked = select_best_match(candidates, Some(200)).expect("match");
        assert_eq!(picked.id, 3);
    }

    #[test]
    fn rejects_candidates_outside_duration_tolerance() {
        let candidates = vec![make_record(
            1,
            "Test",
            "Artist",
            None,
            Some(300.0),
            Some("[00:01.00]wrong edit"),
            None,
            false,
        )];
        assert!(select_best_match(candidates, Some(200)).is_none());
    }

    #[test]
    fn penalizes_live_remix_cover_over_studio_track() {
        let candidates = vec![
            make_record(
                1,
                "Midnight City (Live)",
                "M83",
                None,
                Some(243.0),
                Some("[00:01.00]live"),
                None,
                false,
            ),
            make_record(
                2,
                "Midnight City",
                "M83",
                Some("Hurry Up, We're Dreaming"),
                Some(244.0),
                Some("[00:01.00]studio"),
                None,
                false,
            ),
        ];
        let picked = select_best_match_for_query(
            candidates,
            "M83",
            "Midnight City",
            Some("Hurry Up, We're Dreaming"),
            Some(243),
        )
        .expect("studio match");
        assert_eq!(picked.id, 2);
    }

    #[test]
    fn extracts_primary_artist_from_collaborations() {
        assert_eq!(extract_primary_artist("Daft Punk, Pharrell Williams"), "Daft Punk");
        assert_eq!(extract_primary_artist("Kendrick Lamar feat. SZA"), "Kendrick Lamar");
        assert_eq!(extract_primary_artist("M83"), "M83");
    }

    #[test]
    fn cleans_youtube_music_and_video_noise() {
        let (a, t) = clean_media_metadata("YOASOBI - Topic", "Idol (Official Music Video) [HD]");
        assert_eq!(a, "YOASOBI");
        assert_eq!(t, "Idol");

        let (a2, t2) = clean_media_metadata("Frank Ocean", "Nights (Acoustic)");
        assert_eq!(a2, "Frank Ocean");
        assert_eq!(t2, "Nights (Acoustic)");
    }

    #[test]
    fn synced_standard_album_beats_plain_deluxe_album() {
        let candidates = vec![
            make_record(
                1,
                "Starboy",
                "The Weeknd",
                Some("Starboy (Deluxe)"),
                Some(230.0),
                None,
                Some("plain deluxe"),
                false,
            ),
            make_record(
                2,
                "Starboy",
                "The Weeknd",
                Some("Starboy"),
                Some(230.0),
                Some("[00:01.00]synced standard"),
                None,
                false,
            ),
        ];
        let picked = select_best_match_for_query(
            candidates,
            "The Weeknd",
            "Starboy",
            Some("Starboy (Deluxe)"),
            Some(230),
        )
        .expect("synced match");
        assert_eq!(picked.id, 2);
    }

    #[test]
    fn synced_remastered_beats_plain_exact_title_but_remix_does_not() {
        let candidates = vec![
            make_record(1, "Dreams", "Fleetwood Mac", None, Some(257.0), None, Some("plain"), false),
            make_record(
                2,
                "Dreams (2004 Remaster)",
                "Fleetwood Mac",
                None,
                Some(257.0),
                Some("[00:01.00]synced remaster"),
                None,
                false,
            ),
            make_record(
                3,
                "Dreams (Remix)",
                "Fleetwood Mac",
                None,
                Some(257.0),
                Some("[00:01.00]synced remix"),
                None,
                false,
            ),
        ];
        let picked = select_best_match_for_query(
            candidates,
            "Fleetwood Mac",
            "Dreams",
            None,
            Some(257),
        )
        .expect("remaster synced");
        assert_eq!(picked.id, 2);

        let studio_vs_remix = vec![
            make_record(1, "Dreams", "Fleetwood Mac", None, Some(257.0), None, Some("plain studio"), false),
            make_record(
                3,
                "Dreams (Remix)",
                "Fleetwood Mac",
                None,
                Some(257.0),
                Some("[00:01.00]synced remix"),
                None,
                false,
            ),
        ];
        let studio = select_best_match_for_query(
            studio_vs_remix,
            "Fleetwood Mac",
            "Dreams",
            None,
            Some(257),
        )
        .expect("studio plain over remix");
        assert_eq!(studio.id, 1);
    }

    #[test]
    fn resolve_exact_or_search_upgrades_plain_only_to_synced() {
        let plain_exact = make_record(1, "Song", "Artist", Some("Single"), Some(200.0), None, Some("plain"), false);
        let synced_search = make_record(2, "Song", "Artist", Some("Album"), Some(200.0), Some("[00:01.00]synced"), None, false);
        let plain_search = make_record(3, "Song", "Artist", Some("Other"), Some(201.0), None, Some("plain 2"), false);

        let upgraded = resolve_exact_or_search(Some(plain_exact.clone()), Some(synced_search));
        assert_eq!(upgraded.record.as_ref().map(|r| r.id), Some(2));
        assert_eq!(upgraded.source, Some("lrclib-search"));

        let kept_plain = resolve_exact_or_search(Some(plain_exact), Some(plain_search));
        assert_eq!(kept_plain.record.as_ref().map(|r| r.id), Some(1));
        assert_eq!(kept_plain.source, Some("lrclib-get"));
    }

    #[test]
    fn rejects_empty_candidate_title_and_artist() {
        let candidates = vec![make_record(
            1,
            "",
            "",
            None,
            Some(200.0),
            Some("[00:01.00]bad"),
            None,
            false,
        )];
        assert!(select_best_match(candidates, Some(200)).is_none());
    }

    #[test]
    fn extracts_primary_artist_safely_with_case_expanding_unicode() {
        assert_eq!(
            extract_primary_artist("İrem Derici, Mustafa Ceceli"),
            "İrem Derici"
        );
        assert_eq!(
            extract_primary_artist("BİRİKİM, Şanışer"),
            "BİRİKİM"
        );
        assert_eq!(
            extract_primary_artist("İİİ FEAT. Guest"),
            "İİİ"
        );
    }

    #[test]
    fn ignores_empty_stub_fallback_in_resolve_exact_or_search() {
        let empty_stub = make_record(1, "Song", "Artist", None, Some(200.0), None, None, false);
        let plain_search = make_record(
            2,
            "Song",
            "Artist",
            Some("Album"),
            Some(200.0),
            None,
            Some("valid plain"),
            false,
        );
        let res = resolve_exact_or_search(Some(empty_stub), Some(plain_search));
        assert_eq!(res.record.as_ref().map(|r| r.id), Some(2));
        assert_eq!(res.source, Some("lrclib-search"));
    }

    #[test]
    fn variant_keywords_respect_word_boundaries_for_studio_albums() {
        let candidates = vec![
            make_record(
                1,
                "Harder, Better, Faster, Stronger",
                "Daft Punk",
                Some("Discovery"),
                Some(224.0),
                Some("[00:01.00]synced studio"),
                None,
                false,
            ),
            make_record(
                2,
                "Harder, Better, Faster, Stronger",
                "Daft Punk",
                None,
                Some(224.0),
                None,
                Some("plain single"),
                false,
            ),
        ];
        // "Discovery" contains "cover" as a substring, so it must NOT be penalized as a cover.
        let picked = select_best_match_for_query(
            candidates,
            "Daft Punk",
            "Harder, Better, Faster, Stronger",
            None,
            Some(224),
        )
        .expect("discovery synced");
        assert_eq!(picked.id, 1);

        assert!(!contains_keyword_boundary("recovery alive deliverance", "cover"));
        assert!(!contains_keyword_boundary("recovery alive deliverance", "live"));
        assert!(contains_keyword_boundary("song (live at budokan)", "live"));
        assert!(contains_keyword_boundary("song - piano cover", "cover"));
    }
}
