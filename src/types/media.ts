export type PlaybackStatus = "playing" | "paused" | "stopped";

export interface TrackInfo {
  title: string;
  artist: string;
  album: string | null;
  durationMs: number;
  sourceApp: string | null;
}

export interface MediaState {
  track: TrackInfo | null;
  status: PlaybackStatus;
  positionMs: number;
  anchorTimestampMs: number;
  provider: string;
}

export interface LyricLine {
  timeMs: number;
  text: string;
}

export type LyricsStatus =
  | "idle"
  | "loading"
  | "synced"
  | "plain"
  | "instrumental"
  | "notFound"
  | "error";

export interface LyricsPayload {
  trackKey: string;
  status: LyricsStatus;
  lines: LyricLine[];
  plainLyrics: string | null;
  source: string | null;
  error: string | null;
  manualOverride?: boolean;
}

export interface LyricsCandidateSummary {
  id: number;
  trackName: string;
  artistName: string;
  albumName: string | null;
  durationSec: number | null;
  hasSynced: boolean;
  instrumental: boolean;
  previewLine: string | null;
}

export interface SpotifyAuthStatus {
  connected: boolean;
  clientId: string;
  expiresAtMs: number | null;
  error: string | null;
}

export const EVENT_MEDIA_STATE_CHANGED = "media://state-changed";
export const EVENT_LYRICS_UPDATED = "lyrics://updated";
export const EVENT_SPOTIFY_AUTH_CHANGED = "spotify://auth-changed";
