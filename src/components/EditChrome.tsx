import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  AlignCenter,
  AlignLeft,
  AlignRight,
  AlertTriangle,
  EyeOff,
  GripHorizontal,
  ListMusic,
  Loader2,
  Lock,
  Music,
  RotateCcw,
  Settings,
  X,
} from "lucide-react";
import type { OverlayStatus } from "../types/overlay";
import {
  EVENT_SPOTIFY_AUTH_CHANGED,
  type LyricsPayload,
  type MediaState,
  type SpotifyAuthStatus,
} from "../types/media";
import type { OverlaySettings, TextAlignment } from "../types/settings";
import { LyricPickerModal } from "./LyricPickerModal";

interface EditChromeProps {
  status: OverlayStatus;
  media: MediaState;
  lyrics: LyricsPayload;
  settings: OverlaySettings;
  settingsOpen: boolean;
  onToggleSettings: () => void;
  onUpdateSetting: <K extends keyof OverlaySettings>(
    key: K,
    value: OverlaySettings[K],
  ) => void;
  onResetVisualSettings: () => void;
  onLock: () => void;
  onHide: () => void;
  children: ReactNode;
}

type ResizeDir =
  | "East"
  | "North"
  | "NorthEast"
  | "NorthWest"
  | "South"
  | "SouthEast"
  | "SouthWest"
  | "West";

function startResize(direction: ResizeDir) {
  void getCurrentWindow().startResizeDragging(direction);
}

function formatShortcutLabel(shortcut: string): string {
  return shortcut.replace("CommandOrControl", "Ctrl");
}

function formatOffset(ms: number): string {
  return ms > 0 ? `+${ms}ms` : `${ms}ms`;
}

export function EditChrome({
  status,
  media,
  lyrics,
  settings,
  settingsOpen,
  onToggleSettings,
  onUpdateSetting,
  onResetVisualSettings,
  onLock,
  onHide,
  children,
}: EditChromeProps) {
  const [shortcutDraft, setShortcutDraft] = useState(status.shortcut);
  const [pickerOpen, setPickerOpen] = useState(false);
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
        onUpdateSetting("shortcut", next.shortcut);
      }
    } catch (err) {
      console.error("Failed to update shortcut:", err);
    }
  };

  const nudgeOffset = (delta: number) => {
    const next = Math.max(-5000, Math.min(5000, settings.offsetMs + delta));
    onUpdateSetting("offsetMs", next);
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
    <div className="relative flex h-full w-full flex-col rounded-xl border border-white/25 bg-neutral-950/50 backdrop-blur-sm">
      {/* Top Drag Header */}
      <header
        data-tauri-drag-region
        className="flex h-8 shrink-0 cursor-move items-center justify-between border-b border-white/10 px-3 text-xs text-white/85"
      >
        <div data-tauri-drag-region className="pointer-events-none flex items-center gap-2">
          <GripHorizontal className="h-3.5 w-3.5 text-sky-400" />
          <span className="font-medium tracking-wide">Overlayrical</span>
          <span className="rounded bg-white/10 px-1.5 py-0.5 text-[10px] text-white/70">
            Edit Mode
          </span>
        </div>

        <div className="flex items-center gap-1">
          {!status.shortcutRegistered && (
            <span
              title={status.shortcutError ?? "Global shortcut unavailable"}
              className="mr-1 inline-flex items-center gap-1 rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] text-amber-300"
            >
              <AlertTriangle className="h-3 w-3" />
              Hotkey Conflict
            </span>
          )}

          <button
            type="button"
            onClick={() => setPickerOpen((open) => !open)}
            title="Switch Lyrics / Search LRCLIB"
            className={`inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[11px] transition-colors ${
              pickerOpen
                ? "bg-sky-500/30 text-sky-200"
                : "text-white/75 hover:bg-white/10 hover:text-white"
            }`}
          >
            <ListMusic className="h-3.5 w-3.5" />
            Lyrics
          </button>

          <button
            type="button"
            onClick={() => {
              setPickerOpen(false);
              onToggleSettings();
            }}
            title="Overlay Settings"
            className={`rounded p-1 transition-colors ${
              settingsOpen
                ? "bg-sky-500/30 text-sky-200"
                : "text-white/75 hover:bg-white/10 hover:text-white"
            }`}
          >
            <Settings className="h-3.5 w-3.5" />
          </button>

          <button
            type="button"
            onClick={onHide}
            title="Hide Overlay (restore via System Tray)"
            className="rounded p-1 text-white/75 transition-colors hover:bg-white/10 hover:text-white"
          >
            <EyeOff className="h-3.5 w-3.5" />
          </button>

          <button
            type="button"
            onClick={onLock}
            title={`Lock Overlay (${formatShortcutLabel(status.shortcut)})`}
            className="inline-flex items-center gap-1 rounded bg-sky-500/25 px-2 py-0.5 text-[11px] font-medium text-sky-200 transition-colors hover:bg-sky-500/40"
          >
            <Lock className="h-3 w-3" />
            Lock
          </button>
        </div>
      </header>

      {/* Main Content Area */}
      <div className="relative flex flex-1 items-center justify-center overflow-hidden px-4 py-2">
        {children}

        {pickerOpen && (
          <LyricPickerModal
            track={media.track}
            lyrics={lyrics}
            onClose={() => setPickerOpen(false)}
          />
        )}

        {/* Settings Popover */}
        {settingsOpen && !pickerOpen && (
          <div className="lyric-scrollbar absolute right-2 top-2 z-20 max-h-[calc(100%-1rem)] w-80 overflow-y-auto rounded-lg border border-white/20 bg-neutral-900/95 p-3 text-xs text-white shadow-xl backdrop-blur-md">
            <div className="mb-2.5 flex items-center justify-between border-b border-white/10 pb-1.5">
              <span className="font-semibold text-white/95">Overlay Settings</span>
              <div className="flex items-center gap-1">
                <button
                  type="button"
                  onClick={onResetVisualSettings}
                  title="Reset visual & timing settings"
                  className="rounded p-1 text-white/60 hover:bg-white/10 hover:text-white"
                >
                  <RotateCcw className="h-3 w-3" />
                </button>
                <button
                  type="button"
                  onClick={onToggleSettings}
                  className="rounded p-0.5 text-white/60 hover:bg-white/10 hover:text-white"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>

            <div className="space-y-2.5 text-[11px] text-white/85">
              {/* Font Size */}
              <div>
                <div className="mb-1 flex items-center justify-between">
                  <span className="text-white/65">Font Size</span>
                  <span className="font-mono text-[10px] text-sky-300">
                    {settings.fontSize}px
                  </span>
                </div>
                <input
                  type="range"
                  min={16}
                  max={42}
                  step={1}
                  value={settings.fontSize}
                  onChange={(e) => onUpdateSetting("fontSize", Number(e.target.value))}
                  className="h-1.5 w-full cursor-pointer accent-sky-400"
                />
              </div>

              {/* Opacity */}
              <div>
                <div className="mb-1 flex items-center justify-between">
                  <span className="text-white/65">Text Opacity</span>
                  <span className="font-mono text-[10px] text-sky-300">
                    {Math.round(settings.opacity * 100)}%
                  </span>
                </div>
                <input
                  type="range"
                  min={30}
                  max={100}
                  step={5}
                  value={Math.round(settings.opacity * 100)}
                  onChange={(e) =>
                    onUpdateSetting("opacity", Number(e.target.value) / 100)
                  }
                  className="h-1.5 w-full cursor-pointer accent-sky-400"
                />
              </div>

              {/* Alignment */}
              <div className="flex items-center justify-between">
                <span className="text-white/65">Alignment</span>
                <div className="inline-flex rounded border border-white/15 bg-white/5 p-0.5">
                  {(
                    [
                      ["left", AlignLeft],
                      ["center", AlignCenter],
                      ["right", AlignRight],
                    ] as Array<[TextAlignment, typeof AlignLeft]>
                  ).map(([value, Icon]) => (
                    <button
                      key={value}
                      type="button"
                      onClick={() => onUpdateSetting("alignment", value)}
                      title={`Align ${value}`}
                      className={`rounded px-2 py-0.5 transition-colors ${
                        settings.alignment === value
                          ? "bg-sky-500/35 text-sky-200"
                          : "text-white/60 hover:text-white"
                      }`}
                    >
                      <Icon className="h-3.5 w-3.5" />
                    </button>
                  ))}
                </div>
              </div>

              {/* Timing Offset */}
              <div className="flex items-center justify-between">
                <span className="text-white/65">Timing Offset</span>
                <div className="inline-flex items-center gap-1">
                  <button
                    type="button"
                    onClick={() => nudgeOffset(-100)}
                    className="rounded border border-white/15 bg-white/5 px-1.5 py-0.5 font-mono text-[10px] hover:bg-white/15"
                  >
                    -100
                  </button>
                  <button
                    type="button"
                    onClick={() => onUpdateSetting("offsetMs", 0)}
                    title="Reset offset to 0ms"
                    className="min-w-[54px] rounded bg-white/10 px-1.5 py-0.5 text-center font-mono text-[10px] text-sky-200 hover:bg-white/15"
                  >
                    {formatOffset(settings.offsetMs)}
                  </button>
                  <button
                    type="button"
                    onClick={() => nudgeOffset(100)}
                    className="rounded border border-white/15 bg-white/5 px-1.5 py-0.5 font-mono text-[10px] hover:bg-white/15"
                  >
                    +100
                  </button>
                </div>
              </div>

              {/* Display Toggles */}
              <div className="grid grid-cols-3 gap-1 pt-0.5 text-[10px]">
                <button
                  type="button"
                  onClick={() =>
                    onUpdateSetting("showAdjacentLines", !settings.showAdjacentLines)
                  }
                  className={`rounded border px-1.5 py-1 transition-colors ${
                    settings.showAdjacentLines
                      ? "border-sky-400/40 bg-sky-500/20 text-sky-200"
                      : "border-white/15 bg-white/5 text-white/55"
                  }`}
                >
                  Prev/Next: {settings.showAdjacentLines ? "On" : "Off"}
                </button>
                <button
                  type="button"
                  onClick={() =>
                    onUpdateSetting(
                      "plainLyricsMode",
                      settings.plainLyricsMode === "show" ? "hide" : "show",
                    )
                  }
                  className={`rounded border px-1.5 py-1 transition-colors ${
                    settings.plainLyricsMode === "show"
                      ? "border-sky-400/40 bg-sky-500/20 text-sky-200"
                      : "border-white/15 bg-white/5 text-white/55"
                  }`}
                >
                  Plain: {settings.plainLyricsMode === "show" ? "Show" : "Hide"}
                </button>
                <button
                  type="button"
                  onClick={() =>
                    onUpdateSetting("showInstrumental", !settings.showInstrumental)
                  }
                  className={`rounded border px-1.5 py-1 transition-colors ${
                    settings.showInstrumental
                      ? "border-sky-400/40 bg-sky-500/20 text-sky-200"
                      : "border-white/15 bg-white/5 text-white/55"
                  }`}
                >
                  Instr: {settings.showInstrumental ? "Show" : "Hide"}
                </button>
              </div>

              {/* Global Shortcut */}
              <div className="border-t border-white/10 pt-2">
                <div className="mb-1 flex items-center justify-between">
                  <span className="text-white/65">Toggle Hotkey</span>
                  <span
                    className={
                      status.shortcutRegistered ? "text-emerald-400" : "text-amber-300"
                    }
                  >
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
              </div>

              {/* Media Provider & Spotify PKCE */}
              <div className="border-t border-white/10 pt-2">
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
                      Redirect URI: <code className="text-white/70">http://127.0.0.1:43821/callback</code>
                    </p>
                  </div>
                )}

                {(providerError || spotifyAuth.error) && (
                  <p className="mt-1 rounded bg-amber-500/15 p-1.5 text-[10px] text-amber-200">
                    {providerError ?? spotifyAuth.error}
                  </p>
                )}
              </div>

              {/* Live Media & Lyrics Status */}
              <div className="border-t border-white/10 pt-2">
                <div className="mb-1 flex items-center justify-between text-[10px] font-medium text-white/75">
                  <span className="inline-flex items-center gap-1">
                    <Music className="h-3 w-3 text-sky-400" />
                    Media &amp; Lyrics
                  </span>
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      onClick={() => {
                        onToggleSettings();
                        setPickerOpen(true);
                      }}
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
                      {media.track.title} —{" "}
                      <span className="text-white/65">{media.track.artist}</span>
                    </p>
                    <div className="flex items-center justify-between text-white/60">
                      <span>
                        Playback:{" "}
                        <span className="capitalize text-white/85">{media.status}</span>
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
                      <div className="text-[9px] text-white/45">
                        Source: {lyrics.source}
                      </div>
                    )}
                    {lyrics.error && (
                      <p className="truncate text-[9px] text-amber-300" title={lyrics.error}>
                        {lyrics.error}
                      </p>
                    )}
                  </div>
                ) : (
                  <p className="text-[10px] text-white/45">
                    No active media session detected.
                  </p>
                )}
              </div>
            </div>
          </div>
        )}
      </div>

      {/* Edge & Corner Resize Handles */}
      <div
        onMouseDown={() => startResize("North")}
        className="absolute inset-x-3 top-0 h-1 cursor-n-resize"
      />
      <div
        onMouseDown={() => startResize("South")}
        className="absolute inset-x-3 bottom-0 h-1 cursor-s-resize"
      />
      <div
        onMouseDown={() => startResize("West")}
        className="absolute inset-y-3 left-0 w-1 cursor-w-resize"
      />
      <div
        onMouseDown={() => startResize("East")}
        className="absolute inset-y-3 right-0 w-1 cursor-e-resize"
      />
      <div
        onMouseDown={() => startResize("NorthWest")}
        className="absolute left-0 top-0 h-2.5 w-2.5 cursor-nw-resize"
      />
      <div
        onMouseDown={() => startResize("NorthEast")}
        className="absolute right-0 top-0 h-2.5 w-2.5 cursor-ne-resize"
      />
      <div
        onMouseDown={() => startResize("SouthWest")}
        className="absolute bottom-0 left-0 h-2.5 w-2.5 cursor-sw-resize"
      />
      <div
        onMouseDown={() => startResize("SouthEast")}
        className="absolute bottom-0 right-0 h-2.5 w-2.5 cursor-se-resize"
      />
    </div>
  );
}
