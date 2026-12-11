import { memo, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Loader2, Music } from "lucide-react";
import { useOverlayMode } from "../../hooks/useOverlayMode";
import type { UpdateSettingOptions } from "../../hooks/useSettings";
import {
  EVENT_SPOTIFY_AUTH_CHANGED,
  type LyricsPayload,
  type MediaState,
  type SpotifyAuthStatus,
} from "../../types/media";
import type { OverlayStatus } from "../../types/overlay";
import type { OverlaySettings } from "../../types/settings";

function formatOffset(ms: number): string {
  return ms > 0 ? `+${ms}ms` : `${ms}ms`;
}

interface TimingAndProviderSectionProps {
  settings: OverlaySettings;
  media: MediaState;
  lyrics: LyricsPayload;
  updateSetting: <K extends keyof OverlaySettings>(
    key: K,
    value: OverlaySettings[K],
    opts?: UpdateSettingOptions,
  ) => void;
  onSwitchToLyrics: () => void;
}

export const TimingAndProviderSection = memo(function TimingAndProviderSection({
  settings,
  media,
  lyrics,
  updateSetting,
  onSwitchToLyrics,
}: TimingAndProviderSectionProps) {
  const { status } = useOverlayMode(true);
  const [shortcutDraft, setShortcutDraft] = useState(status.shortcut);
  const [activeProvider, setActiveProvider] = useState("windows-smtc");
  const [spotifyAuth, setSpotifyAuth] = useState<SpotifyAuthStatus>({
    connected: false,
    clientId: "",
    expiresAtMs: null,
    error: null,
  });
  const [clientIdDraft, setClientIdDraft] = useState("");
  const [spotifyBusy, setSpotifyBusy] = useState(false);
  const [providerError, setProviderError] = useState<string | null>(null);

  useEffect(() => {
    setShortcutDraft(status.shortcut);
  }, [status.shortcut]);

  useEffect(() => {
    let active = true;

    invoke<string>("get_active_provider")
      .then((p) => {
        if (active) setActiveProvider(p);
      })
      .catch(() => {});

    invoke<SpotifyAuthStatus>("get_spotify_auth_status")
      .then((auth) => {
        if (!active) return;
        setSpotifyAuth(auth);
        if (auth.clientId) setClientIdDraft(auth.clientId);
      })
      .catch(() => {});

    const unlistenAuth = listen<SpotifyAuthStatus>(
      EVENT_SPOTIFY_AUTH_CHANGED,
      (event) => {
        if (!active) return;
        setSpotifyAuth(event.payload);
        if (event.payload.clientId) {
          setClientIdDraft(event.payload.clientId);
        }
      },
    );

    return () => {
      active = false;
      void unlistenAuth.then((fn) => fn());
    };
  }, []);

  const applyShortcut = async () => {
    const trimmed = shortcutDraft.trim();
    if (!trimmed) return;
    try {
      const next = await invoke<OverlayStatus>("update_global_shortcut", {
        shortcutStr: trimmed,
      });
      if (next.shortcutRegistered) {
        updateSetting("shortcut", next.shortcut);
      }
    } catch (err) {
      console.error("Failed to update shortcut:", err);
    }
  };

  const nudgeGlobalOffset = (delta: number) => {
    const next = Math.max(-5000, Math.min(5000, settings.offsetMs + delta));
    updateSetting("offsetMs", next);
  };

  const nudgeTrackOffset = (delta: number) => {
    const current = lyrics.trackOffsetMs ?? 0;
    const next = Math.max(-10000, Math.min(10000, current + delta));
    void invoke("set_track_offset", { offsetMs: next }).catch((err) => {
      console.error("Failed to update per-track offset:", err);
    });
  };

  const resetTrackOffset = () => {
    void invoke("set_track_offset", { offsetMs: 0 }).catch(() => {});
  };

  const switchProvider = async (provider: "windows-smtc" | "spotify-api") => {
    setProviderError(null);
    try {
      const next = await invoke<string>("set_media_provider", { provider });
      setActiveProvider(next);
    } catch (err) {
      setProviderError(String(err));
    }
  };

  const handleSpotifyLogin = async () => {
    if (!clientIdDraft.trim()) {
      setProviderError("Enter your Spotify App Client ID first.");
      return;
    }
    setSpotifyBusy(true);
    setProviderError(null);
    try {
      const auth = await invoke<SpotifyAuthStatus>("start_spotify_login", {
        clientId: clientIdDraft.trim(),
      });
      setSpotifyAuth(auth);
    } catch (err) {
      setProviderError(String(err));
    } finally {
      setSpotifyBusy(false);
    }
  };

  const handleSpotifyLogout = async () => {
    setProviderError(null);
    try {
      const auth = await invoke<SpotifyAuthStatus>("logout_spotify");
      setSpotifyAuth(auth);
    } catch (err) {
      setProviderError(String(err));
    }
  };

  return (
    <>
      {/* Timing Offsets (Per-Track + Global) & Visibility */}
      <section className="space-y-2 border-t border-white/10 pt-2.5">
        {media.track && (
          <div className="flex items-center justify-between">
            <span
              className="text-sky-200/90"
              title="Saved permanently for the currently playing song"
            >
              This Track Offset
            </span>
            <div className="inline-flex items-center gap-1">
              <button
                type="button"
                onClick={() => nudgeTrackOffset(-100)}
                className="rounded border border-sky-400/30 bg-sky-500/10 px-1.5 py-0.5 font-mono text-[10px] hover:bg-sky-500/25"
              >
                -100
              </button>
              <button
                type="button"
                onClick={resetTrackOffset}
                title="Reset this track's offset to 0ms"
                className="min-w-[54px] rounded bg-sky-500/20 px-1.5 py-0.5 text-center font-mono text-[10px] text-sky-200 hover:bg-sky-500/30"
              >
                {formatOffset(lyrics.trackOffsetMs ?? 0)}
              </button>
              <button
                type="button"
                onClick={() => nudgeTrackOffset(100)}
                className="rounded border border-sky-400/30 bg-sky-500/10 px-1.5 py-0.5 font-mono text-[10px] hover:bg-sky-500/25"
              >
                +100
              </button>
            </div>
          </div>
        )}

        <div className="flex items-center justify-between">
          <span className="text-white/65">Global Offset</span>
          <div className="inline-flex items-center gap-1">
            <button
              type="button"
              onClick={() => nudgeGlobalOffset(-100)}
              className="rounded border border-white/15 bg-white/5 px-1.5 py-0.5 font-mono text-[10px] hover:bg-white/15"
            >
              -100
            </button>
            <button
              type="button"
              onClick={() => updateSetting("offsetMs", 0)}
              title="Reset global offset to 0ms"
              className="min-w-[54px] rounded bg-white/10 px-1.5 py-0.5 text-center font-mono text-[10px] text-white/85 hover:bg-white/15"
            >
              {formatOffset(settings.offsetMs)}
            </button>
            <button
              type="button"
              onClick={() => nudgeGlobalOffset(100)}
              className="rounded border border-white/15 bg-white/5 px-1.5 py-0.5 font-mono text-[10px] hover:bg-white/15"
            >
              +100
            </button>
          </div>
        </div>

        <button
          type="button"
          onClick={() => updateSetting("hideWhenNotPlaying", !settings.hideWhenNotPlaying)}
          title="Hide locked overlay whenever playback is paused, stopped, or closed"
          className={`flex w-full items-center justify-between rounded border px-2 py-1 text-[10px] transition-colors ${
            settings.hideWhenNotPlaying
              ? "border-sky-400/45 bg-sky-500/20 text-sky-100"
              : "border-white/15 bg-white/5 text-white/60 hover:text-white"
          }`}
        >
          <span>Hide Overlay When Not Playing</span>
          <span className="font-mono font-medium">
            {settings.hideWhenNotPlaying ? "On" : "Off"}
          </span>
        </button>

        <div className="grid grid-cols-2 gap-1 text-[10px]">
          <button
            type="button"
            onClick={() =>
              updateSetting(
                "plainLyricsMode",
                settings.plainLyricsMode === "show" ? "hide" : "show",
              )
            }
            className={`rounded border px-2 py-1 transition-colors ${
              settings.plainLyricsMode === "show"
                ? "border-sky-400/40 bg-sky-500/20 text-sky-200"
                : "border-white/15 bg-white/5 text-white/55"
            }`}
          >
            Plain Lyrics: {settings.plainLyricsMode === "show" ? "Show" : "Hide"}
          </button>
          <button
            type="button"
            onClick={() => updateSetting("showInstrumental", !settings.showInstrumental)}
            className={`rounded border px-2 py-1 transition-colors ${
              settings.showInstrumental
                ? "border-sky-400/40 bg-sky-500/20 text-sky-200"
                : "border-white/15 bg-white/5 text-white/55"
            }`}
          >
            Instrumental: {settings.showInstrumental ? "Show" : "Hide"}
          </button>
        </div>
      </section>

      {/* Global Shortcut */}
      <section className="border-t border-white/10 pt-2.5">
        <div className="mb-1 flex items-center justify-between">
          <span className="text-white/65">Toggle Hotkey</span>
          <span className={status.shortcutRegistered ? "text-emerald-400" : "text-amber-300"}>
            {status.shortcutRegistered ? "Active" : "Tray Fallback"}
          </span>
        </div>
        <div className="flex items-center gap-1">
          <input
            type="text"
            value={shortcutDraft}
            onChange={(e) => setShortcutDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") void applyShortcut();
            }}
            placeholder="CommandOrControl+Shift+L"
            className="min-w-0 flex-1 rounded border border-white/15 bg-black/40 px-2 py-1 font-mono text-[10px] text-white outline-none focus:border-sky-400"
          />
          <button
            type="button"
            onClick={() => void applyShortcut()}
            className="rounded bg-white/15 px-2 py-1 text-[10px] font-medium hover:bg-white/25"
          >
            Apply
          </button>
        </div>
        {status.shortcutError && (
          <p className="mt-1 rounded bg-amber-500/15 p-1.5 text-[10px] text-amber-200">
            {status.shortcutError}
          </p>
        )}
      </section>

      {/* Media Provider & Spotify PKCE */}
      <section className="border-t border-white/10 pt-2.5">
        <div className="mb-1 flex items-center justify-between">
          <span className="text-white/65">Media Provider</span>
          <span
            className={`text-[10px] ${
              spotifyAuth.connected ? "text-emerald-400" : "text-white/50"
            }`}
          >
            {spotifyAuth.connected ? "Spotify Linked" : "Spotify Unlinked"}
          </span>
        </div>

        <div className="grid grid-cols-2 gap-1 text-[10px]">
          <button
            type="button"
            onClick={() => void switchProvider("windows-smtc")}
            className={`rounded border px-2 py-1 font-medium transition-colors ${
              activeProvider === "windows-smtc"
                ? "border-sky-400/50 bg-sky-500/25 text-sky-100"
                : "border-white/15 bg-white/5 text-white/65 hover:text-white"
            }`}
          >
            Windows SMTC
          </button>
          <button
            type="button"
            onClick={() => void switchProvider("spotify-api")}
            className={`rounded border px-2 py-1 font-medium transition-colors ${
              activeProvider === "spotify-api"
                ? "border-emerald-400/50 bg-emerald-500/25 text-emerald-100"
                : "border-white/15 bg-white/5 text-white/65 hover:text-white"
            }`}
          >
            Spotify Web API
          </button>
        </div>

        {(activeProvider === "spotify-api" || spotifyAuth.connected) && (
          <div className="mt-2 space-y-1.5 rounded border border-white/10 bg-black/25 p-2 text-[10px]">
            <div className="flex items-center gap-1">
              <input
                type="text"
                value={clientIdDraft}
                onChange={(e) => setClientIdDraft(e.target.value)}
                placeholder="Spotify Client ID"
                className="min-w-0 flex-1 rounded border border-white/15 bg-black/40 px-1.5 py-1 font-mono text-[10px] text-white outline-none focus:border-emerald-400"
              />
              {spotifyAuth.connected ? (
                <button
                  type="button"
                  onClick={() => void handleSpotifyLogout()}
                  className="rounded bg-white/15 px-2 py-1 font-medium text-white/85 hover:bg-white/25"
                >
                  Disconnect
                </button>
              ) : (
                <button
                  type="button"
                  disabled={spotifyBusy}
                  onClick={() => void handleSpotifyLogin()}
                  className="inline-flex items-center gap-1 rounded bg-emerald-500/30 px-2 py-1 font-medium text-emerald-100 hover:bg-emerald-500/45 disabled:opacity-50"
                >
                  {spotifyBusy && <Loader2 className="h-3 w-3 animate-spin" />}
                  Connect
                </button>
              )}
            </div>
            <p className="text-[9px] text-white/45">
              Redirect URI:{" "}
              <code className="text-white/70">http://127.0.0.1:43821/callback</code>
            </p>
          </div>
        )}

        {(providerError || spotifyAuth.error) && (
          <p className="mt-1 rounded bg-amber-500/15 p-1.5 text-[10px] text-amber-200">
            {providerError ?? spotifyAuth.error}
          </p>
        )}
      </section>

      {/* Live Media & Lyrics Status */}
      <section className="border-t border-white/10 pt-2.5">
        <div className="mb-1 flex items-center justify-between text-[10px] font-medium text-white/75">
          <span className="inline-flex items-center gap-1">
            <Music className="h-3 w-3 text-sky-400" />
            Media &amp; Lyrics
          </span>
          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={onSwitchToLyrics}
              className="rounded bg-sky-500/20 px-1.5 py-0.5 text-[9px] text-sky-200 hover:bg-sky-500/35"
            >
              Switch Lyrics
            </button>
            <span className="rounded bg-white/10 px-1 py-0.5 font-mono text-[9px] text-white/60">
              {media.provider}
            </span>
          </div>
        </div>

        {media.track ? (
          <div className="space-y-0.5 text-[10px]">
            <p
              className="truncate font-medium text-white/90"
              title={`${media.track.artist} - ${media.track.title}`}
            >
              {media.track.title} — <span className="text-white/65">{media.track.artist}</span>
            </p>
            <div className="flex items-center justify-between text-white/60">
              <span>
                Playback: <span className="capitalize text-white/85">{media.status}</span>
              </span>
              <span>
                Lyrics:{" "}
                <span className="text-sky-300">
                  {lyrics.status}
                  {lyrics.status === "synced" ? ` (${lyrics.lines.length})` : ""}
                </span>
              </span>
            </div>
            {lyrics.source && (
              <div className="text-[9px] text-white/45">Source: {lyrics.source}</div>
            )}
            {lyrics.error && (
              <p className="truncate text-[9px] text-amber-300" title={lyrics.error}>
                {lyrics.error}
              </p>
            )}
          </div>
        ) : (
          <p className="text-[10px] text-white/45">No active media session detected.</p>
        )}
      </section>
    </>
  );
});
