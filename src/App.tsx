import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { EditChrome } from "./components/EditChrome";
import { LyricDisplay } from "./components/LyricDisplay";
import { ProgressBar } from "./components/ProgressBar";
import { SettingsWindow } from "./components/SettingsWindow";
import { TrackInfoBar } from "./components/TrackInfoBar";
import { useActiveCustomFont } from "./hooks/useCustomFonts";
import { useForegroundApp } from "./hooks/useForegroundApp";
import { useLyricSync } from "./hooks/useLyricSync";
import { useMediaStatus } from "./hooks/useMediaStatus";
import { useOverlayMode } from "./hooks/useOverlayMode";
import { useSettings } from "./hooks/useSettings";
import { EVENT_PREVIEW_TRANSITION, type SettingsTab } from "./types/overlay";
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

  // Never overwrite saved floating windowBounds while locked (programmatic profile moves only).
  const { settings } = useSettings({
    trackWindowBounds: true,
    suspendBoundsSave: status.isLocked,
  });

  const { isBlacklisted, activeProfileApp, effectiveSettings } = useMemo(
    () => resolveEffectiveSettings(settings, status.isLocked ? foreground?.processName : null),
    [settings, status.isLocked, foreground?.processName],
  );

  // Dynamically apply per-app window bounds when switching apps in Locked mode,
  // and cleanly restore base bounds whenever returning to base or unlocking into Edit Mode.
  const lastProfileKeyRef = useRef<string>("__base__");
  useEffect(() => {
    const targetKey = status.isLocked ? (activeProfileApp ?? "__base__") : "__base__";
    if (targetKey === lastProfileKeyRef.current) return;
    lastProfileKeyRef.current = targetKey;

    if (effectiveSettings.windowBounds) {
      const b = effectiveSettings.windowBounds;
      void invoke("apply_window_bounds", {
        x: b.x,
        y: b.y,
        width: b.width,
        height: b.height,
      }).catch(() => {});
    }
  }, [status.isLocked, activeProfileApp, effectiveSettings.windowBounds]);

  useActiveCustomFont(effectiveSettings.font);

  const [previewStep, setPreviewStep] = useState(0);
  useEffect(() => {
    let active = true;
    const unlisten = listen(EVENT_PREVIEW_TRANSITION, () => {
      if (active) setPreviewStep((n) => n + 1);
    });
    return () => {
      active = false;
      void unlisten.then((fn) => fn());
    };
  }, []);

  // Reset preview offset automatically when locking or resuming playback.
  useEffect(() => {
    if (status.isLocked || media.status === "playing") {
      setPreviewStep(0);
    }
  }, [status.isLocked, media.status, lyrics.trackKey]);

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

  const trackInfoElement = (
    <TrackInfoBar
      media={media}
      config={effectiveSettings.trackInfo}
      alignment={effectiveSettings.alignment}
      font={effectiveSettings.font}
      opacity={effectiveSettings.opacity}
      accentColor={accentColor}
      isLocked={status.isLocked}
    />
  );

  const progressElement = (
    <ProgressBar
      media={media}
      config={effectiveSettings.progressBar}
      alignment={effectiveSettings.alignment}
      opacity={effectiveSettings.opacity}
      accentColor={accentColor}
      isLocked={status.isLocked}
      isHidden={isOverlayHidden}
    />
  );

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
      className={`flex max-h-full min-h-0 w-full flex-col items-center gap-1.5 overflow-hidden ${
        bg.enabled && hasVisibleContent ? "" : "py-1"
      } transition-colors duration-300 ${
        bg.enabled && bg.blur && hasVisibleContent ? "backdrop-blur-md" : ""
      }`}
      style={bgStyle}
    >
      {effectiveSettings.trackInfo.position === "top" && trackInfoElement}
      {effectiveSettings.progressBar.position === "top" && progressElement}
      <LyricDisplay
        media={media}
        lyrics={lyrics}
        activeIndex={activeIndex}
        settings={effectiveSettings}
        isLocked={status.isLocked}
        previewStep={previewStep}
      />
      {effectiveSettings.progressBar.position === "bottom" && progressElement}
      {effectiveSettings.trackInfo.position === "bottom" && trackInfoElement}
    </div>
  );

  if (status.isLocked) {
    return (
      <main
        className={`flex h-full w-full items-center justify-center overflow-hidden bg-transparent px-2 transition-all duration-300 ease-in-out ${
          hideLockedOverlay
            ? "translate-y-1.5 opacity-0"
            : "translate-y-0 opacity-100"
        }`}
      >
        {content}
      </main>
    );
  }

  return (
    <main className="h-full w-full bg-transparent p-1">
      <EditChrome
        status={status}
        actionError={actionError}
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
