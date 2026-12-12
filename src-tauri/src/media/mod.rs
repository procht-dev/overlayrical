pub mod color;
#[cfg(target_os = "windows")]
pub mod smtc;

use serde::{Deserialize, Serialize};
use std::{
    future::Future,
    pin::Pin,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::watch;

/// Tauri event emitted when track metadata, playback status, or seek position changes.
pub const EVENT_MEDIA_STATE_CHANGED: &str = "media://state-changed";

#[cfg(target_os = "windows")]
pub const PROVIDER_WINDOWS_SMTC: &str = "windows-smtc";

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Normalized playback state across all media providers.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum PlaybackStatus {
    Playing,
    Paused,
    #[default]
    Stopped,
}

/// Normalized track metadata extracted from a media provider.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrackInfo {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: u64,
    pub source_app: Option<String>,
    #[serde(default)]
    pub accent_color: Option<String>,
}

impl TrackInfo {
    /// Returns a normalized identity key suitable for detecting track changes.
    pub fn identity_key(&self) -> String {
        format!(
            "{}::{}::{}",
            self.artist.trim().to_lowercase(),
            self.title.trim().to_lowercase(),
            (self.duration_ms + 500) / 1000
        )
    }
}

/// Snapshot of current playback emitted to the coordinator and frontend.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MediaState {
    pub track: Option<TrackInfo>,
    pub status: PlaybackStatus,
    pub position_ms: u64,
    pub anchor_timestamp_ms: u64,
    pub provider: String,
}

impl Default for MediaState {
    fn default() -> Self {
        Self {
            track: None,
            status: PlaybackStatus::Stopped,
            position_ms: 0,
            anchor_timestamp_ms: now_unix_ms(),
            provider: "none".to_string(),
        }
    }
}

/// Provider abstraction allowing OS-native media watchers (Windows SMTC, future MPRIS/MediaRemote)
/// to be swapped without touching the UI.
pub trait MediaProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn run<'a>(&'a self, tx: watch::Sender<MediaState>) -> BoxFuture<'a, Result<(), String>>;
}

#[cfg(not(target_os = "windows"))]
struct UnsupportedOsProvider;

#[cfg(not(target_os = "windows"))]
impl MediaProvider for UnsupportedOsProvider {
    fn name(&self) -> &'static str {
        "unsupported"
    }

    fn run<'a>(&'a self, tx: watch::Sender<MediaState>) -> BoxFuture<'a, Result<(), String>> {
        Box::pin(async move {
            let _ = tx.send(MediaState {
                track: None,
                status: PlaybackStatus::Stopped,
                position_ms: 0,
                anchor_timestamp_ms: now_unix_ms(),
                provider: "unsupported".to_string(),
            });
            std::future::pending::<()>().await;
            Ok(())
        })
    }
}

/// Returns current Unix epoch time in milliseconds.
pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Instantiates the OS-native media provider for the current platform.
pub fn create_provider() -> Box<dyn MediaProvider> {
    #[cfg(target_os = "windows")]
    {
        let _ = PROVIDER_WINDOWS_SMTC;
        Box::new(smtc::SmtcProvider::new())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Box::new(UnsupportedOsProvider)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_identity_key_normalizes_case_and_whitespace() {
        let a = TrackInfo {
            title: "  Nights ".to_string(),
            artist: "Frank Ocean".to_string(),
            album: Some("Blonde".to_string()),
            duration_ms: 307_200,
            source_app: Some("Spotify.exe".to_string()),
            accent_color: None,
        };
        let b = TrackInfo {
            title: "nights".to_string(),
            artist: "frank ocean ".to_string(),
            album: None,
            duration_ms: 307_400,
            source_app: None,
            accent_color: None,
        };
        assert_eq!(a.identity_key(), b.identity_key());
    }
}
