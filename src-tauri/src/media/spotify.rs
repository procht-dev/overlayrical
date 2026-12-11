use std::sync::{Arc, OnceLock, RwLock};
use std::time::Duration;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::Rng;
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_store::StoreExt;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::{watch, Notify},
    time::timeout,
};

use super::{
    color::extract_accent_color_hex, now_unix_ms, BoxFuture, MediaProvider, MediaState,
    PlaybackStatus, TrackInfo,
};
use crate::state::{
    emit_to_active_windows, read_or_recover, write_or_recover, SETTINGS_STORE_FILE,
};

pub const SPOTIFY_REDIRECT_URI: &str = "http://127.0.0.1:43821/callback";
const SPOTIFY_LISTEN_ADDR: &str = "127.0.0.1:43821";
const SPOTIFY_AUTH_URL: &str = "https://accounts.spotify.com/authorize";
const SPOTIFY_TOKEN_URL: &str = "https://accounts.spotify.com/api/token";
const SPOTIFY_NOW_PLAYING_URL: &str = "https://api.spotify.com/v1/me/player/currently-playing";
const SPOTIFY_SCOPES: &str = "user-read-currently-playing user-read-playback-state";
const STORE_KEY_SPOTIFY_AUTH: &str = "spotifyAuth";
pub const EVENT_SPOTIFY_AUTH_CHANGED: &str = "spotify://auth-changed";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyAuthData {
    pub client_id: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyAuthStatus {
    pub connected: bool,
    pub client_id: String,
    pub expires_at_ms: Option<u64>,
    pub error: Option<String>,
}

impl SpotifyAuthStatus {
    pub fn from_auth(auth: Option<&SpotifyAuthData>, error: Option<String>) -> Self {
        match auth {
            Some(a) => Self {
                connected: !a.refresh_token.is_empty(),
                client_id: a.client_id.clone(),
                expires_at_ms: Some(a.expires_at_ms),
                error,
            },
            None => Self {
                connected: false,
                client_id: String::new(),
                expires_at_ms: None,
                error,
            },
        }
    }
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: u64,
}

#[derive(Debug, Deserialize)]
struct SpotifyCurrentlyPlaying {
    is_playing: bool,
    progress_ms: Option<u64>,
    item: Option<SpotifyTrackItem>,
}

#[derive(Debug, Deserialize)]
struct SpotifyTrackItem {
    name: String,
    duration_ms: u64,
    #[serde(default)]
    artists: Vec<SpotifyArtist>,
    album: Option<SpotifyAlbum>,
}

#[derive(Debug, Deserialize)]
struct SpotifyArtist {
    name: String,
}

#[derive(Debug, Deserialize)]
struct SpotifyAlbum {
    name: String,
    #[serde(default)]
    images: Vec<SpotifyImage>,
}

#[derive(Debug, Deserialize)]
struct SpotifyImage {
    url: String,
    width: Option<u32>,
}

static AUTH_NOTIFY: OnceLock<Arc<Notify>> = OnceLock::new();
static SPOTIFY_HTTP: OnceLock<Client> = OnceLock::new();

fn spotify_auth_notify() -> &'static Arc<Notify> {
    AUTH_NOTIFY.get_or_init(|| Arc::new(Notify::new()))
}

fn spotify_http_client() -> &'static Client {
    SPOTIFY_HTTP.get_or_init(|| {
        Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|err| {
                eprintln!("[overlayrical] spotify reqwest builder warning: {err}");
                Client::new()
            })
    })
}
pub struct SpotifyProvider {
    auth: Arc<RwLock<Option<SpotifyAuthData>>>,
    app: AppHandle,
}

impl SpotifyProvider {
    pub fn new(app: AppHandle, auth: Arc<RwLock<Option<SpotifyAuthData>>>) -> Self {
        Self { auth, app }
    }
}

impl MediaProvider for SpotifyProvider {
    fn name(&self) -> &'static str {
        "spotify-api"
    }

    fn run<'a>(&'a self, tx: watch::Sender<MediaState>) -> BoxFuture<'a, Result<(), String>> {
        Box::pin(async move { run_spotify_poll_loop(&self.app, &self.auth, tx).await })
    }
}

/// Loads persisted Spotify OAuth tokens from `settings.json`.
pub fn load_saved_auth(app: &AppHandle) -> Option<SpotifyAuthData> {
    let store = app.store(SETTINGS_STORE_FILE).ok()?;
    let val = store.get(STORE_KEY_SPOTIFY_AUTH)?;
    serde_json::from_value::<SpotifyAuthData>(val).ok()
}

/// Saves or clears Spotify OAuth tokens in `settings.json` off the Tokio async worker pool.
pub async fn save_auth_async(app: AppHandle, auth: Option<SpotifyAuthData>) {
    let _ = tokio::task::spawn_blocking(move || {
        save_auth_blocking(&app, auth.as_ref());
    })
    .await;
}

fn save_auth_blocking(app: &AppHandle, auth: Option<&SpotifyAuthData>) {
    if let Ok(store) = app.store(SETTINGS_STORE_FILE) {
        match auth {
            Some(data) => {
                if let Ok(val) = serde_json::to_value(data) {
                    store.set(STORE_KEY_SPOTIFY_AUTH, val);
                }
            }
            None => {
                let _ = store.delete(STORE_KEY_SPOTIFY_AUTH);
            }
        }
        let _ = store.save();
    }
}

/// Generates a PKCE `(code_verifier, code_challenge_s256)` pair.
pub fn generate_pkce_pair() -> (String, String) {
    let mut random_bytes = [0u8; 48];
    rand::rng().fill_bytes(&mut random_bytes);
    let verifier = URL_SAFE_NO_PAD.encode(random_bytes);
    let challenge = compute_s256_challenge(&verifier);
    (verifier, challenge)
}

pub fn compute_s256_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

fn generate_state_token() -> String {
    let mut bytes = [0u8; 16];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Runs the PKCE OAuth 2.0 browser flow using a local `127.0.0.1:43821` loopback listener.
pub async fn login_with_pkce(
    app: &AppHandle,
    client_id: &str,
    auth_slot: &Arc<RwLock<Option<SpotifyAuthData>>>,
) -> Result<SpotifyAuthStatus, String> {
    let trimmed_id = client_id.trim().to_string();
    if trimmed_id.is_empty() {
        return Err("Spotify Client ID cannot be empty".to_string());
    }

    let listener = TcpListener::bind(SPOTIFY_LISTEN_ADDR)
        .await
        .map_err(|e| format!("Failed to bind local callback {SPOTIFY_LISTEN_ADDR}: {e}"))?;

    let (verifier, challenge) = generate_pkce_pair();
    let expected_state = generate_state_token();

    let mut auth_url = reqwest::Url::parse(SPOTIFY_AUTH_URL)
        .map_err(|e| format!("Invalid Spotify auth URL: {e}"))?;
    auth_url
        .query_pairs_mut()
        .append_pair("client_id", &trimmed_id)
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", SPOTIFY_REDIRECT_URI)
        .append_pair("scope", SPOTIFY_SCOPES)
        .append_pair("code_challenge_method", "S256")
        .append_pair("code_challenge", &challenge)
        .append_pair("state", &expected_state);

    app.opener()
        .open_url(auth_url.as_str(), None::<&str>)
        .map_err(|e| format!("Failed to open browser for Spotify login: {e}"))?;

    let code = await_loopback_code(listener, &expected_state).await?;
    let token = exchange_code_for_token(&trimmed_id, &code, &verifier).await?;

    let new_auth = SpotifyAuthData {
        client_id: trimmed_id,
        access_token: token.access_token,
        refresh_token: token.refresh_token.unwrap_or_default(),
        expires_at_ms: now_unix_ms().saturating_add(token.expires_in * 1000),
    };

    *write_or_recover(auth_slot) = Some(new_auth.clone());
    save_auth_async(app.clone(), Some(new_auth.clone())).await;
    spotify_auth_notify().notify_waiters();

    let status = SpotifyAuthStatus::from_auth(Some(&new_auth), None);
    emit_to_active_windows(app, EVENT_SPOTIFY_AUTH_CHANGED, &status);
    Ok(status)
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

async fn read_request_head(stream: &mut tokio::net::TcpStream) -> Result<String, String> {
    const MAX_HEADER_BYTES: usize = 8192;
    let mut collected = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];

    while collected.len() < MAX_HEADER_BYTES {
        let n = stream
            .read(&mut chunk)
            .await
            .map_err(|e| format!("Callback read error: {e}"))?;
        if n == 0 {
            break;
        }
        collected.extend_from_slice(&chunk[..n]);
        if collected.windows(2).any(|w| w == b"\r\n") {
            break;
        }
    }

    Ok(String::from_utf8_lossy(&collected).into_owned())
}

async fn await_loopback_code(
    listener: TcpListener,
    expected_state: &str,
) -> Result<String, String> {
    let deadline = Duration::from_secs(120);
    timeout(deadline, async {
        loop {
            let (mut stream, _) = listener
                .accept()
                .await
                .map_err(|e| format!("Callback accept error: {e}"))?;

            let req_text = read_request_head(&mut stream).await?;
            let first_line = req_text.lines().next().unwrap_or("");
            let path = first_line.split_whitespace().nth(1).unwrap_or("");

            if !path.starts_with("/callback") {
                let _ = stream
                    .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
                    .await;
                continue;
            }

            let params = parse_query_params(path);
            if let Some(err) = params.iter().find(|(k, _)| k == "error").map(|(_, v)| v) {
                let safe_err = escape_html(err);
                let body = format!(
                    "<html><body style='font-family:sans-serif;padding:2rem'><h2>Spotify login canceled</h2><p>{safe_err}</p></body></html>"
                );
                let _ = write_html_response(&mut stream, "400 Bad Request", &body).await;
                return Err(format!("Spotify authorization denied: {err}"));
            }

            let state = params
                .iter()
                .find(|(k, _)| k == "state")
                .map(|(_, v)| v.as_str());
            if state != Some(expected_state) {
                let _ = write_html_response(
                    &mut stream,
                    "400 Bad Request",
                    "<html><body><h2>Invalid OAuth state</h2></body></html>",
                )
                .await;
                return Err("OAuth state mismatch".to_string());
            }

            let Some(code) = params
                .into_iter()
                .find(|(k, _)| k == "code")
                .map(|(_, v)| v)
            else {
                let _ = write_html_response(
                    &mut stream,
                    "400 Bad Request",
                    "<html><body><h2>Missing authorization code</h2></body></html>",
                )
                .await;
                return Err("Missing authorization code".to_string());
            };

            let _ = write_html_response(
                &mut stream,
                "200 OK",
                "<html><body style='font-family:sans-serif;padding:2rem;background:#111;color:#fff'><h2>Spotify Connected!</h2><p>You can close this tab and return to Overlayrical.</p></body></html>",
            )
            .await;
            return Ok(code);
        }
    })
    .await
    .map_err(|_| "Spotify login timed out after 120 seconds".to_string())?
}

async fn write_html_response(
    stream: &mut tokio::net::TcpStream,
    status: &str,
    body: &str,
) -> std::io::Result<()> {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(resp.as_bytes()).await?;
    stream.flush().await
}

pub fn parse_query_params(path: &str) -> Vec<(String, String)> {
    let Ok(url) = reqwest::Url::parse(&format!("http://127.0.0.1{path}")) else {
        return Vec::new();
    };
    url.query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

async fn exchange_code_for_token(
    client_id: &str,
    code: &str,
    verifier: &str,
) -> Result<TokenResponse, String> {
    let http = spotify_http_client();

    let resp = http
        .post(SPOTIFY_TOKEN_URL)
        .form(&[
            ("client_id", client_id),
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", SPOTIFY_REDIRECT_URI),
            ("code_verifier", verifier),
        ])
        .send()
        .await
        .map_err(|e| format!("Spotify token exchange failed: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Spotify token exchange HTTP {status}: {body}"));
    }

    resp.json::<TokenResponse>()
        .await
        .map_err(|e| format!("Failed to decode Spotify token response: {e}"))
}

async fn refresh_access_token(
    http: &Client,
    current: &SpotifyAuthData,
) -> Result<SpotifyAuthData, String> {
    if current.refresh_token.trim().is_empty() {
        return Err("Missing Spotify refresh token".to_string());
    }

    let resp = http
        .post(SPOTIFY_TOKEN_URL)
        .form(&[
            ("client_id", current.client_id.as_str()),
            ("grant_type", "refresh_token"),
            ("refresh_token", current.refresh_token.as_str()),
        ])
        .send()
        .await
        .map_err(|e| format!("Spotify token refresh failed: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        return Err(format!("Spotify token refresh returned HTTP {status}"));
    }

    let token = resp
        .json::<TokenResponse>()
        .await
        .map_err(|e| format!("Spotify refresh decode failed: {e}"))?;

    Ok(SpotifyAuthData {
        client_id: current.client_id.clone(),
        access_token: token.access_token,
        refresh_token: token
            .refresh_token
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| current.refresh_token.clone()),
        expires_at_ms: now_unix_ms().saturating_add(token.expires_in * 1000),
    })
}

async fn run_spotify_poll_loop(
    app: &AppHandle,
    auth_slot: &Arc<RwLock<Option<SpotifyAuthData>>>,
    tx: watch::Sender<MediaState>,
) -> Result<(), String> {
    let http = spotify_http_client();

    let mut last_was_empty = false;
    let mut cached_art_url: Option<String> = None;
    let mut cached_accent: Option<String> = None;

    loop {
        let current_auth = read_or_recover(auth_slot).clone();

        let Some(mut auth) = current_auth else {
            if !last_was_empty {
                let _ = tx.send(MediaState {
                    track: None,
                    status: PlaybackStatus::Stopped,
                    position_ms: 0,
                    anchor_timestamp_ms: now_unix_ms(),
                    provider: "spotify-api".to_string(),
                });
                last_was_empty = true;
            }
            // Wait until user connects Spotify (0% idle CPU when unlinked).
            spotify_auth_notify().notified().await;
            continue;
        };

        // Proactively refresh if expiring within 60 seconds.
        if now_unix_ms().saturating_add(60_000) >= auth.expires_at_ms {
            match refresh_access_token(http, &auth).await {
                Ok(refreshed) => {
                    *write_or_recover(auth_slot) = Some(refreshed.clone());
                    save_auth_async(app.clone(), Some(refreshed.clone())).await;
                    emit_to_active_windows(
                        app,
                        EVENT_SPOTIFY_AUTH_CHANGED,
                        &SpotifyAuthStatus::from_auth(Some(&refreshed), None),
                    );
                    auth = refreshed;
                }
                Err(err) => {
                    emit_to_active_windows(
                        app,
                        EVENT_SPOTIFY_AUTH_CHANGED,
                        &SpotifyAuthStatus::from_auth(Some(&auth), Some(err)),
                    );
                    tokio::time::sleep(Duration::from_secs(10)).await;
                    continue;
                }
            }
        }

        let resp = http
            .get(SPOTIFY_NOW_PLAYING_URL)
            .bearer_auth(&auth.access_token)
            .send()
            .await;

        let sleep_secs = match resp {
            Ok(r) => match r.status() {
                StatusCode::OK => {
                    let mut is_playing = false;
                    if let Ok(payload) = r.json::<SpotifyCurrentlyPlaying>().await {
                        is_playing = payload.is_playing;
                        last_was_empty = payload.item.is_none();
                        let art_url = payload
                            .item
                            .as_ref()
                            .and_then(|item| item.album.as_ref())
                            .and_then(|alb| {
                                alb.images
                                    .iter()
                                    .min_by_key(|img| img.width.unwrap_or(u32::MAX))
                                    .map(|img| img.url.clone())
                            });

                        if art_url != cached_art_url {
                            cached_art_url = art_url.clone();
                            cached_accent = match art_url {
                                Some(ref url) => fetch_image_accent(http, url).await,
                                None => None,
                            };
                        }

                        let _ = tx.send(map_spotify_payload(payload, cached_accent.clone()));
                    }
                    if is_playing {
                        3
                    } else {
                        6
                    }
                }
                StatusCode::NO_CONTENT => {
                    if !last_was_empty {
                        let _ = tx.send(MediaState {
                            track: None,
                            status: PlaybackStatus::Stopped,
                            position_ms: 0,
                            anchor_timestamp_ms: now_unix_ms(),
                            provider: "spotify-api".to_string(),
                        });
                        last_was_empty = true;
                    }
                    5
                }
                StatusCode::UNAUTHORIZED => {
                    if let Ok(refreshed) = refresh_access_token(http, &auth).await {
                        *write_or_recover(auth_slot) = Some(refreshed.clone());
                        save_auth_async(app.clone(), Some(refreshed)).await;
                    }
                    2
                }
                StatusCode::TOO_MANY_REQUESTS => r
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(10)
                    .clamp(5, 60),
                _ => 6,
            },
            Err(_) => 6,
        };

        tokio::time::sleep(Duration::from_secs(sleep_secs)).await;
    }
}

async fn fetch_image_accent(http: &Client, url: &str) -> Option<String> {
    let resp = http.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    tokio::task::spawn_blocking(move || extract_accent_color_hex(&bytes))
        .await
        .ok()
        .flatten()
}

fn map_spotify_payload(
    payload: SpotifyCurrentlyPlaying,
    accent_color: Option<String>,
) -> MediaState {
    let status = if payload.is_playing {
        PlaybackStatus::Playing
    } else if payload.item.is_some() {
        PlaybackStatus::Paused
    } else {
        PlaybackStatus::Stopped
    };

    let track = payload.item.map(|item| {
        let artist = item
            .artists
            .into_iter()
            .map(|a| a.name)
            .collect::<Vec<_>>()
            .join(", ");
        TrackInfo {
            title: item.name,
            artist,
            album: item.album.map(|a| a.name),
            duration_ms: item.duration_ms,
            source_app: Some("Spotify Web API".to_string()),
            accent_color,
        }
    });

    MediaState {
        track,
        status,
        position_ms: payload.progress_ms.unwrap_or(0),
        anchor_timestamp_ms: now_unix_ms(),
        provider: "spotify-api".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_url_safe_pkce_pair() {
        let (verifier, challenge) = generate_pkce_pair();
        assert!(verifier.len() >= 43);
        assert!(!verifier.contains('='));
        assert!(!challenge.contains('='));
        assert!(!challenge.contains('+'));
        assert!(!challenge.contains('/'));
        assert_eq!(challenge, compute_s256_challenge(&verifier));
    }

    #[test]
    fn parses_callback_query_params() {
        let params = parse_query_params("/callback?code=abc123&state=xyz789");
        assert_eq!(
            params,
            vec![
                ("code".to_string(), "abc123".to_string()),
                ("state".to_string(), "xyz789".to_string())
            ]
        );
    }

    #[test]
    fn maps_spotify_json_to_media_state() {
        let json = r#"{
            "is_playing": true,
            "progress_ms": 42150,
            "item": {
                "name": "Nights",
                "duration_ms": 307151,
                "artists": [{"name": "Frank Ocean"}],
                "album": {"name": "Blonde"}
            }
        }"#;
        let parsed: SpotifyCurrentlyPlaying = serde_json::from_str(json).expect("decode");
        let state = map_spotify_payload(parsed, Some("#7dd3fc".to_string()));
        assert_eq!(state.status, PlaybackStatus::Playing);
        assert_eq!(state.position_ms, 42_150);
        assert_eq!(state.provider, "spotify-api");
        let track = state.track.expect("track");
        assert_eq!(track.title, "Nights");
        assert_eq!(track.artist, "Frank Ocean");
        assert_eq!(track.album.as_deref(), Some("Blonde"));
        assert_eq!(track.duration_ms, 307_151);
    }

    #[test]
    fn escapes_html_special_characters() {
        assert_eq!(
            escape_html("<script>alert('x' & \"y\")</script>"),
            "&lt;script&gt;alert(&#39;x&#39; &amp; &quot;y&quot;)&lt;/script&gt;"
        );
    }
}
