import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  type CSSProperties,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { EditChrome } from "./components/EditChrome";
import { LyricDisplay } from "./components/LyricDisplay";
import { hasVisibleProgressBar, ProgressBar } from "./components/ProgressBar";
import { SettingsWindow } from "./components/SettingsWindow";
import { hasVisibleTrackInfo, TrackInfoBar } from "./components/TrackInfoBar";
import { useActiveCustomFont } from "./hooks/useCustomFonts";
import { useForegroundApp } from "./hooks/useForegroundApp";
import { useLyricSync } from "./hooks/useLyricSync";
import { useMediaStatus } from "./hooks/useMediaStatus";
import { useOverlayMode } from "./hooks/useOverlayMode";
import { useSettings } from "./hooks/useSettings";
import { useUpdater } from "./hooks/useUpdater";
import type { SettingsTab } from "./types/overlay";
import { hasVisibleUpdateNotice } from "./types/updater";
import { hexToRgba, resolveEffectiveSettings } from "./utils/profiles";

function isSettingsView(): boolean {
  if (window.location.hash === "#settings") return true;
  try {
    return getCurrentWindow().label === "settings";
  } catch {
    return false;
  }
}

function MainOverlay() {
  const { status, actionError, setLocked, hideOverlay, toggleSettingsWindow } =
    useOverlayMode();
  const { media, lyrics } = useMediaStatus();
  const foreground = useForegroundApp();
  // Only subscribe to update events while unlocked in Edit Mode (zero IPC/UI while Locked over games).
  const { update } = useUpdater(!status.isLocked);
  const availableUpdateVersion = hasVisibleUpdateNotice(update) ? update.availableVersion : null;

  // Never overwrite saved floating windowBounds while locked (programmatic profile moves only).
  const { settings, loaded: settingsLoaded } = useSettings({
    trackWindowBounds: true,
    suspendBoundsSave: status.isLocked,
  });

  const { isBlacklisted, activeProfileApp, effectiveSettings } = useMemo(
    () => resolveEffectiveSettings(settings, status.isLocked ? foreground?.processName : null),
    [settings, status.isLocked, foreground?.processName],
  );

  // Dynamically apply per-app window bounds when switching apps in Locked mode,
  // and cleanly restore base bounds whenever returning to base or unlocking into Edit Mode.
  // Never re-apply while unlocked on `__base__` so manual user dragging is never fought.
  const lastProfileKeyRef = useRef<string | null>(null);
  const lastLockedBoundsSigRef = useRef<string | null>(null);
  useEffect(() => {
    if (!settingsLoaded) return;
    const targetKey = status.isLocked ? (activeProfileApp ?? "__base__") : "__base__";
    const keyChanged = targetKey !== lastProfileKeyRef.current;
    const b = effectiveSettings.windowBounds;
    const lockedSig = status.isLocked && b ? `${targetKey}:${b.x},${b.y},${b.width},${b.height}` : null;
    // Skip re-applying bounds when locking/unlocking while staying on `__base__` so the
    // already-floating window never snaps back to stale debounced coordinates.
    const lockedProfileBoundsChanged =
      status.isLocked && activeProfileApp !== null && lockedSig !== lastLockedBoundsSigRef.current;

    if (!keyChanged && !lockedProfileBoundsChanged) return;
    const wasUninitialized = lastProfileKeyRef.current === null;
    lastProfileKeyRef.current = targetKey;
    if (status.isLocked) {
      lastLockedBoundsSigRef.current = lockedSig;
    } else {
      lastLockedBoundsSigRef.current = null;
    }

    // On initial hydration into `__base__`, Rust `restore_saved_settings` already positioned it.
    if (wasUninitialized && targetKey === "__base__") return;

    if (b) {
      void invoke("apply_window_bounds", {
        x: b.x,
        y: b.y,
        width: b.width,
        height: b.height,
      }).catch(() => {});
    }
  }, [settingsLoaded, status.isLocked, activeProfileApp, effectiveSettings.windowBounds]);

  useActiveCustomFont(effectiveSettings.font);

  const hasDisplayableLyrics =
    Boolean(media.track) &&
    media.status !== "stopped" &&
    ((lyrics.status === "synced" && lyrics.lines.length > 0) ||
      (lyrics.status === "instrumental" && effectiveSettings.showInstrumental) ||
      (lyrics.status === "plain" &&
        effectiveSettings.plainLyricsMode === "show" &&
        Boolean(lyrics.plainLyrics?.trim())));

  const isNotActivelyPlaying = !media.track || media.status !== "playing";

  // In Locked mode, hide the entire overlay (including Progress Bar, Track Info, and backdrop)
  // whenever the foreground app is blacklisted, playback is idle (if enabled), or the active
  // media has no displayable lyrics (e.g., regular YouTube videos).
  const hideLockedOverlay =
    status.isLocked &&
    (isBlacklisted ||
      !hasDisplayableLyrics ||
      (effectiveSettings.hideWhenNotPlaying && isNotActivelyPlaying));
  const isOverlayHidden = !status.isVisible || hideLockedOverlay;

  const totalOffsetMs = effectiveSettings.offsetMs + (lyrics.trackOffsetMs ?? 0);
  const activeIndex = useLyricSync(media, lyrics, totalOffsetMs, isOverlayHidden);

  const accentColor =
    effectiveSettings.theme.albumArtTint && media.track?.accentColor
      ? media.track.accentColor
      : effectiveSettings.theme.activeColor;

  const handleOpenPanel = useCallback(
    (tab: SettingsTab) => {
      void toggleSettingsWindow(tab);
    },
    [toggleSettingsWindow],
  );

  const handleLock = useCallback(() => {
    void setLocked(true);
  }, [setLocked]);

  const handleHide = useCallback(() => {
    void hideOverlay();
  }, [hideOverlay]);

  const showTrackInfo = hasVisibleTrackInfo(
    media,
    effectiveSettings.trackInfo,
    status.isLocked,
  );
  const showProgressBar = hasVisibleProgressBar(
    media,
    effectiveSettings.progressBar,
    status.isLocked,
  );

  const showTopTrackInfo = showTrackInfo && effectiveSettings.trackInfo.position === "top";
  const showTopProgressBar = showProgressBar && effectiveSettings.progressBar.position === "top";
  const showBottomTrackInfo = showTrackInfo && effectiveSettings.trackInfo.position === "bottom";
  const showBottomProgressBar =
    showProgressBar && effectiveSettings.progressBar.position === "bottom";

  const hasTopZone = showTopTrackInfo || showTopProgressBar;
  const hasBottomZone = showBottomTrackInfo || showBottomProgressBar;

  const trackInfoElement = showTrackInfo ? (
    <TrackInfoBar
      media={media}
      config={effectiveSettings.trackInfo}
      alignment={effectiveSettings.alignment}
      font={effectiveSettings.font}
      fontSize={effectiveSettings.fontSize}
      theme={effectiveSettings.theme}
      opacity={effectiveSettings.opacity}
      accentColor={accentColor}
      isLocked={status.isLocked}
    />
  ) : null;

  const progressElement = showProgressBar ? (
    <ProgressBar
      media={media}
      config={effectiveSettings.progressBar}
      alignment={effectiveSettings.alignment}
      opacity={effectiveSettings.opacity}
      accentColor={accentColor}
      isLocked={status.isLocked}
      isHidden={isOverlayHidden}
    />
  ) : null;

  const bg = effectiveSettings.background;
  const hasVisibleContent = !status.isLocked || hasDisplayableLyrics;

  const bgStyle = useMemo<CSSProperties | undefined>(
    () =>
      bg.enabled && hasVisibleContent
        ? {
            backgroundColor: hexToRgba(bg.color, bg.opacity),
            borderRadius: `${bg.radius}px`,
            padding: `${bg.padding}px`,
          }
        : undefined,
    [bg.enabled, bg.color, bg.opacity, bg.radius, bg.padding, hasVisibleContent],
  );

  const content = (
    <div
      className={`flex max-h-full min-h-0 w-full flex-col items-center overflow-hidden ${
        bg.enabled && hasVisibleContent ? "" : "py-1"
      } transition-colors duration-300 ${
        bg.enabled && bg.blur && hasVisibleContent ? "backdrop-blur-md" : ""
      }`}
      style={bgStyle}
    >
      {hasTopZone && (
        <div className="flex w-full shrink-0 flex-col items-center gap-2 pb-3">
          {showTopTrackInfo && trackInfoElement}
          {showTopProgressBar && progressElement}
        </div>
      )}

      <div className="flex min-h-0 w-full shrink flex-col justify-center overflow-hidden">
        <LyricDisplay
          media={media}
          lyrics={lyrics}
          activeIndex={activeIndex}
          settings={effectiveSettings}
          isLocked={status.isLocked}
        />
      </div>

      {hasBottomZone && (
        <div className="flex w-full shrink-0 flex-col items-center gap-2 pt-3">
          {showBottomProgressBar && progressElement}
          {showBottomTrackInfo && trackInfoElement}
        </div>
      )}
    </div>
  );

  // Single persistent React tree: never wrap/unwrap `{content}` on lock changes and never use
  // `transition-all` on layout containers so `<SyncedLyricReel>` stays mounted with 0px shift.
  return (
    <main
      className={`h-full w-full overflow-hidden bg-transparent p-1 transition-[opacity,transform] duration-300 ease-in-out ${
        hideLockedOverlay ? "translate-y-1.5 opacity-0" : "translate-y-0 opacity-100"
      }`}
    >
      <EditChrome
        status={status}
        isLocked={status.isLocked}
        actionError={actionError}
        availableUpdateVersion={availableUpdateVersion}
        onOpenPanel={handleOpenPanel}
        onLock={handleLock}
        onHide={handleHide}
      >
        {content}
      </EditChrome>
    </main>
  );
}

export function App() {
  return isSettingsView() ? <SettingsWindow /> : <MainOverlay />;
}

export default App;
