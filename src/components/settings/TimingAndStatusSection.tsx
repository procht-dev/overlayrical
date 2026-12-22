import { memo, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Music, RefreshCw } from "lucide-react";
import { useOverlayMode } from "../../hooks/useOverlayMode";
import type { UpdateSettingOptions } from "../../hooks/useSettings";
import type { LyricsPayload, MediaState } from "../../types/media";
import type { OverlayStatus } from "../../types/overlay";
import type { OverlaySettings, PlainLyricsMode } from "../../types/settings";
import type { UpdateState } from "../../types/updater";

function formatOffset(ms: number): string {
  return ms > 0 ? `+${ms}ms` : `${ms}ms`;
}

interface TimingAndStatusSectionProps {
  offsetMs: number;
  hideWhenNotPlaying: boolean;
  autoCheckUpdates: boolean;
  plainLyricsMode: PlainLyricsMode;
  showInstrumental: boolean;
  media: MediaState;
  lyrics: LyricsPayload;
  updateState: UpdateState;
  updateSetting: <K extends keyof OverlaySettings>(
    key: K,
    value: OverlaySettings[K],
    opts?: UpdateSettingOptions,
  ) => void;
  onCheckForUpdates: () => void;
  onSwitchToLyrics: () => void;
}

export const TimingAndStatusSection = memo(function TimingAndStatusSection({
  offsetMs,
  hideWhenNotPlaying,
  autoCheckUpdates,
  plainLyricsMode,
  showInstrumental,
  media,
  lyrics,
  updateState,
  updateSetting,
  onCheckForUpdates,
  onSwitchToLyrics,
}: TimingAndStatusSectionProps) {
  const { status } = useOverlayMode(true);
  const [shortcutDraft, setShortcutDraft] = useState(status.shortcut);
  const [autoStartEnabled, setAutoStartEnabled] = useState(true);
  const [autoStartBusy, setAutoStartBusy] = useState(false);
  const [autoStartError, setAutoStartError] = useState<string | null>(null);
  const mountedRef = useRef(true);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    setShortcutDraft(status.shortcut);
  }, [status.shortcut]);

  useEffect(() => {
    let active = true;
    invoke<boolean>("get_auto_start_enabled")
      .then((enabled) => {
        if (active) setAutoStartEnabled(Boolean(enabled));
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  const toggleAutoStart = async () => {
    if (autoStartBusy) return;
    const next = !autoStartEnabled;
    setAutoStartBusy(true);
    setAutoStartError(null);
    try {
      const applied = await invoke<boolean>("set_auto_start_enabled", { enabled: next });
      if (mountedRef.current) {
        setAutoStartEnabled(Boolean(applied));
      }
    } catch (err) {
      if (mountedRef.current) {
        setAutoStartError(
          err instanceof Error ? err.message : String(err ?? "Could not update Windows startup."),
        );
      }
    } finally {
      if (mountedRef.current) {
        setAutoStartBusy(false);
      }
    }
  };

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
    const next = Math.max(-5000, Math.min(5000, offsetMs + delta));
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
              {formatOffset(offsetMs)}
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
          onClick={() => updateSetting("hideWhenNotPlaying", !hideWhenNotPlaying)}
          title="Hide locked overlay whenever playback is paused, stopped, or closed"
          className={`flex w-full cursor-pointer items-center justify-between rounded border px-2 py-1 text-[10px] transition-colors ${
            hideWhenNotPlaying
              ? "border-sky-400/45 bg-sky-500/20 text-sky-100"
              : "border-white/15 bg-white/5 text-white/60 hover:text-white"
          }`}
        >
          <span>Hide Overlay When Not Playing</span>
          <span className="font-mono font-medium">
            {hideWhenNotPlaying ? "On" : "Off"}
          </span>
        </button>

        <button
          type="button"
          disabled={autoStartBusy}
          onClick={() => void toggleAutoStart()}
          title="Launch Overlayrical automatically when you sign into Windows (On by default)"
          className={`flex w-full cursor-pointer items-center justify-between rounded border px-2 py-1 text-[10px] transition-colors disabled:opacity-60 ${
            autoStartEnabled
              ? "border-sky-400/45 bg-sky-500/20 text-sky-100"
              : "border-white/15 bg-white/5 text-white/60 hover:text-white"
          }`}
        >
          <span>Start on Windows Launch</span>
          <span className="font-mono font-medium">{autoStartEnabled ? "On" : "Off"}</span>
        </button>
        {autoStartError && (
          <p className="rounded bg-amber-500/15 p-1.5 text-[10px] text-amber-200">
            {autoStartError}
          </p>
        )}

        {updateState.supported && (
          <div className="space-y-1.5 pt-0.5">
            <button
              type="button"
              onClick={() => updateSetting("autoCheckUpdates", !autoCheckUpdates)}
              title="Silently check GitHub Releases for new Overlayrical versions in the background"
              className={`flex w-full cursor-pointer items-center justify-between rounded border px-2 py-1 text-[10px] transition-colors ${
                autoCheckUpdates
                  ? "border-sky-400/45 bg-sky-500/20 text-sky-100"
                  : "border-white/15 bg-white/5 text-white/60 hover:text-white"
              }`}
            >
              <span>Auto-Check for Updates</span>
              <span className="font-mono font-medium">{autoCheckUpdates ? "On" : "Off"}</span>
            </button>

            <div className="flex items-center justify-between gap-2 text-[10px]">
              <span className="min-w-0 truncate text-white/55">
                {updateState.status === "checking"
                  ? "Checking GitHub Releases..."
                  : updateState.status === "up-to-date"
                    ? `Up to date (v${updateState.currentVersion})`
                    : updateState.status === "available" && updateState.availableVersion
                      ? `v${updateState.availableVersion} available`
                      : updateState.status === "downloading"
                        ? `Downloading (${updateState.progressPercent ?? 0}%)...`
                        : updateState.status === "installing"
                          ? "Installing update..."
                          : `Current: v${updateState.currentVersion}`}
              </span>
              <button
                type="button"
                disabled={
                  updateState.status === "checking" ||
                  updateState.status === "downloading" ||
                  updateState.status === "installing"
                }
                onClick={onCheckForUpdates}
                className="inline-flex shrink-0 cursor-pointer items-center gap-1 rounded border border-white/15 bg-white/10 px-2 py-0.5 text-[10px] font-medium text-white/85 transition-colors hover:bg-white/20 disabled:opacity-50"
              >
                <RefreshCw
                  className={`h-2.5 w-2.5 ${updateState.status === "checking" ? "animate-spin" : ""}`}
                />
                Check Now
              </button>
            </div>

            {updateState.status === "error" && updateState.error && (
              <p
                className="rounded bg-amber-500/15 p-1.5 text-[9.5px] leading-relaxed text-amber-200"
                title={updateState.error}
              >
                {updateState.error}
              </p>
            )}
          </div>
        )}

        <div className="grid grid-cols-2 gap-1 text-[10px]">
          <button
            type="button"
            onClick={() =>
              updateSetting(
                "plainLyricsMode",
                plainLyricsMode === "show" ? "hide" : "show",
              )
            }
            className={`cursor-pointer rounded border px-2 py-1 transition-colors ${
              plainLyricsMode === "show"
                ? "border-sky-400/40 bg-sky-500/20 text-sky-200"
                : "border-white/15 bg-white/5 text-white/55"
            }`}
          >
            Plain Lyrics: {plainLyricsMode === "show" ? "Show" : "Hide"}
          </button>
          <button
            type="button"
            onClick={() => updateSetting("showInstrumental", !showInstrumental)}
            className={`cursor-pointer rounded border px-2 py-1 transition-colors ${
              showInstrumental
                ? "border-sky-400/40 bg-sky-500/20 text-sky-200"
                : "border-white/15 bg-white/5 text-white/55"
            }`}
          >
            Instrumental: {showInstrumental ? "Show" : "Hide"}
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
              {media.provider === "windows-smtc" ? "Windows SMTC" : media.provider}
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
          <div className="space-y-1 text-[10px]">
            <p className="text-white/45">No active media session detected.</p>
            <p className="text-[9.5px] leading-relaxed text-white/35">
              Using Spotify? Turn on &ldquo;Show desktop overlay when using media keys&rdquo; under
              Spotify Settings → Display.
            </p>
          </div>
        )}
      </section>
    </>
  );
});
