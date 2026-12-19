import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { emitTo, listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { LazyStore } from "@tauri-apps/plugin-store";
import {
  DEFAULT_BACKGROUND,
  DEFAULT_PROGRESS_BAR,
  DEFAULT_SETTINGS,
  DEFAULT_THEME,
  DEFAULT_TRACK_INFO,
  EVENT_SETTINGS_UPDATED,
  SETTINGS_STORE_FILE,
  type BackgroundSettings,
  type OverlaySettings,
  type ProgressBarSettings,
  type ThemeSettings,
  type TrackInfoSettings,
  type WindowBounds,
} from "../types/settings";
import { DEFAULT_FONT, type FontSelection } from "../utils/fonts";
import { normalizeTransitionStyle } from "../utils/transitions";

const store = new LazyStore(SETTINGS_STORE_FILE, { autoSave: 250 });

function getPeerWindowLabel(): string | null {
  try {
    return getCurrentWindow().label === "settings" ? "main" : "settings";
  } catch {
    return null;
  }
}

export interface UpdateSettingOptions {
  /** Coalesce cross-window IPC on rAF and debounce store.set writes (for range/color sliders). */
  throttlePersistMs?: number;
}

function isValidBounds(bounds: WindowBounds): boolean {
  return (
    Number.isFinite(bounds.x) &&
    Number.isFinite(bounds.y) &&
    bounds.x > -20000 &&
    bounds.y > -20000 &&
    bounds.width >= 200 &&
    bounds.height >= 32
  );
}

function clampLineCount(value: unknown, fallback: number): number {
  if (typeof value !== "number" || !Number.isFinite(value)) return fallback;
  return Math.max(1, Math.min(4, Math.round(value)));
}

function normalizeProgressBar(value: unknown): ProgressBarSettings {
  if (!value || typeof value !== "object") {
    return { ...DEFAULT_PROGRESS_BAR };
  }
  const obj = value as Partial<ProgressBarSettings>;
  return {
    showLine: Boolean(obj.showLine),
    showTimer: Boolean(obj.showTimer),
    showCountdown: Boolean(obj.showCountdown),
    position: obj.position === "top" ? "top" : "bottom",
  };
}

function normalizeFont(value: unknown): FontSelection {
  if (!value || typeof value !== "object") {
    return { ...DEFAULT_FONT };
  }
  const obj = value as Partial<FontSelection>;
  const source =
    obj.source === "system" || obj.source === "imported" ? obj.source : "builtin";
  const fontVal =
    typeof obj.value === "string" && obj.value.trim().length > 0
      ? obj.value.trim()
      : DEFAULT_FONT.value;
  return {
    source,
    value: fontVal,
    fileName: typeof obj.fileName === "string" ? obj.fileName : undefined,
  };
}

function normalizeTheme(value: unknown): ThemeSettings {
  if (!value || typeof value !== "object") {
    return { ...DEFAULT_THEME };
  }
  const obj = value as Partial<ThemeSettings>;
  return {
    activeColor:
      typeof obj.activeColor === "string" ? obj.activeColor : DEFAULT_THEME.activeColor,
    contextColor:
      typeof obj.contextColor === "string" ? obj.contextColor : DEFAULT_THEME.contextColor,
    outlineColor:
      typeof obj.outlineColor === "string" ? obj.outlineColor : DEFAULT_THEME.outlineColor,
    outlineWidth:
      typeof obj.outlineWidth === "number" && Number.isFinite(obj.outlineWidth)
        ? Math.max(0, Math.min(3, obj.outlineWidth))
        : DEFAULT_THEME.outlineWidth,
    albumArtTint: Boolean(obj.albumArtTint),
  };
}

function normalizeTrackInfo(value: unknown): TrackInfoSettings {
  if (!value || typeof value !== "object") {
    return { ...DEFAULT_TRACK_INFO };
  }
  const obj = value as Partial<TrackInfoSettings>;
  return {
    showTitle: Boolean(obj.showTitle),
    showArtist: Boolean(obj.showArtist),
    showAlbum: Boolean(obj.showAlbum),
    position: obj.position === "bottom" ? "bottom" : "top",
  };
}

function normalizeBackground(value: unknown): BackgroundSettings {
  if (!value || typeof value !== "object") {
    return { ...DEFAULT_BACKGROUND };
  }
  const obj = value as Partial<BackgroundSettings>;
  return {
    enabled: Boolean(obj.enabled),
    color: typeof obj.color === "string" ? obj.color : DEFAULT_BACKGROUND.color,
    opacity:
      typeof obj.opacity === "number" && Number.isFinite(obj.opacity)
        ? Math.max(0.05, Math.min(0.95, obj.opacity))
        : DEFAULT_BACKGROUND.opacity,
    blur: typeof obj.blur === "boolean" ? obj.blur : DEFAULT_BACKGROUND.blur,
    radius:
      typeof obj.radius === "number" && Number.isFinite(obj.radius)
        ? Math.max(0, Math.min(32, Math.round(obj.radius)))
        : DEFAULT_BACKGROUND.radius,
    padding:
      typeof obj.padding === "number" && Number.isFinite(obj.padding)
        ? Math.max(0, Math.min(32, Math.round(obj.padding)))
        : DEFAULT_BACKGROUND.padding,
  };
}

interface UseSettingsOptions {
  /** Only the main overlay window persists windowBounds and repositions Settings on move. */
  trackWindowBounds?: boolean;
  /** Skip saving floating windowBounds while locked (programmatic per-app profile moves only). */
  suspendBoundsSave?: boolean;
}

export function useSettings(options: UseSettingsOptions = {}) {
  const { trackWindowBounds = false, suspendBoundsSave = false } = options;
  const [settings, setSettings] = useState<OverlaySettings>(DEFAULT_SETTINGS);
  const [loaded, setLoaded] = useState(false);
  const boundsTimerRef = useRef<number | null>(null);
  const repositionTimerRef = useRef<number | null>(null);
  const lastUnlockedBoundsRef = useRef<WindowBounds | null>(null);
  const hasPendingBoundsRef = useRef(false);
  const programmaticBoundsInFlightRef = useRef(false);
  const programmaticBoundsGenRef = useRef(0);
  const programmaticSettleTimerRef = useRef<number | null>(null);
  const prevSuspendRef = useRef(suspendBoundsSave);
  const pendingEmitRef = useRef<Partial<OverlaySettings> | null>(null);
  const emitRafRef = useRef<number | null>(null);
  const pendingStoreRef = useRef<Partial<OverlaySettings> | null>(null);
  const storeTimerRef = useRef<number | null>(null);
  const suspendRef = useRef(suspendBoundsSave);
  suspendRef.current = suspendBoundsSave;

  const flushStoreWrites = useCallback(() => {
    if (storeTimerRef.current !== null) {
      window.clearTimeout(storeTimerRef.current);
      storeTimerRef.current = null;
    }
    const batch = pendingStoreRef.current;
    pendingStoreRef.current = null;
    if (!batch) return;
    for (const [key, value] of Object.entries(batch)) {
      void store.set(key, value).catch((err) => {
        console.error(`Failed to persist setting '${key}':`, err);
      });
    }
  }, []);

  const flushPeerEmit = useCallback(() => {
    if (emitRafRef.current !== null) {
      window.cancelAnimationFrame(emitRafRef.current);
      emitRafRef.current = null;
    }
    const batch = pendingEmitRef.current;
    pendingEmitRef.current = null;
    if (!batch) return;
    const peer = getPeerWindowLabel();
    if (peer) {
      void emitTo(peer, EVENT_SETTINGS_UPDATED, batch).catch(() => {});
    }
  }, []);

  useEffect(() => {
    return () => {
      flushPeerEmit();
      flushStoreWrites();
    };
  }, [flushPeerEmit, flushStoreWrites]);

  useEffect(() => {
    let active = true;

    async function hydrate() {
      try {
        await store.init();
        const entries = await store.entries<unknown>();
        if (!active) return;

        const rawMap = new Map(entries);
        const restored: Partial<OverlaySettings> = {};
        for (const [key, value] of entries) {
          if (key in DEFAULT_SETTINGS && value !== undefined) {
            (restored as Record<string, unknown>)[key] = value;
          }
        }

        if (!rawMap.has("contextLineMode") && rawMap.get("showAdjacentLines") === false) {
          restored.contextLineMode = "current";
        }

        restored.font = normalizeFont(restored.font);
        restored.previousLineCount = clampLineCount(
          restored.previousLineCount,
          DEFAULT_SETTINGS.previousLineCount,
        );
        restored.upcomingLineCount = clampLineCount(
          restored.upcomingLineCount,
          DEFAULT_SETTINGS.upcomingLineCount,
        );
        restored.progressBar = normalizeProgressBar(restored.progressBar);
        restored.trackInfo = normalizeTrackInfo(restored.trackInfo);
        restored.theme = normalizeTheme(restored.theme);
        restored.background = normalizeBackground(restored.background);
        if (typeof restored.hideWhenNotPlaying !== "boolean") {
          restored.hideWhenNotPlaying = DEFAULT_SETTINGS.hideWhenNotPlaying;
        }
        if (typeof restored.autoCheckUpdates !== "boolean") {
          restored.autoCheckUpdates = DEFAULT_SETTINGS.autoCheckUpdates;
        }
        if (
          typeof restored.skippedUpdateVersion !== "string" ||
          restored.skippedUpdateVersion.trim().length === 0
        ) {
          restored.skippedUpdateVersion = null;
        } else {
          restored.skippedUpdateVersion = restored.skippedUpdateVersion.trim();
        }
        if (typeof restored.smoothTransitions !== "boolean") {
          restored.smoothTransitions = DEFAULT_SETTINGS.smoothTransitions;
        }
        restored.transitionStyle = normalizeTransitionStyle(
          rawMap.get("transitionStyle"),
          rawMap.get("smoothTransitions"),
        );
        restored.smoothTransitions = restored.transitionStyle !== "instant";
        if (
          restored.romanizationMode !== "subtitle" &&
          restored.romanizationMode !== "replace"
        ) {
          restored.romanizationMode = "off";
        }
        if (!Array.isArray(restored.blacklistedApps)) {
          restored.blacklistedApps = [];
        }
        if (!restored.appProfiles || typeof restored.appProfiles !== "object") {
          restored.appProfiles = {};
        }

        if (
          !lastUnlockedBoundsRef.current &&
          restored.windowBounds &&
          isValidBounds(restored.windowBounds)
        ) {
          lastUnlockedBoundsRef.current = restored.windowBounds;
        }
        setSettings((prev) => ({ ...prev, ...restored }));
      } catch (err) {
        console.error("Failed to load settings store:", err);
      } finally {
        if (active) setLoaded(true);
      }
    }

    void hydrate();

    const unlistenSync = listen<Partial<OverlaySettings>>(
      EVENT_SETTINGS_UPDATED,
      (event) => {
        if (!active || !event.payload) return;
        setSettings((prev) => ({
          ...prev,
          ...event.payload,
          font: event.payload.font ? normalizeFont(event.payload.font) : prev.font,
          progressBar: event.payload.progressBar
            ? normalizeProgressBar(event.payload.progressBar)
            : prev.progressBar,
          trackInfo: event.payload.trackInfo
            ? normalizeTrackInfo(event.payload.trackInfo)
            : prev.trackInfo,
          theme: event.payload.theme ? normalizeTheme(event.payload.theme) : prev.theme,
          background: event.payload.background
            ? normalizeBackground(event.payload.background)
            : prev.background,
        }));
      },
    );

    return () => {
      active = false;
      void unlistenSync.then((fn) => fn());
    };
  }, []);

  const commitWindowBounds = useCallback((nextBounds: WindowBounds) => {
    setSettings((prev) => ({ ...prev, windowBounds: nextBounds }));
    const peer = getPeerWindowLabel();
    if (peer) {
      void emitTo(peer, EVENT_SETTINGS_UPDATED, { windowBounds: nextBounds }).catch(() => {});
    }
    void store.set("windowBounds", nextBounds).catch((err) => {
      console.error("Failed to persist window bounds:", err);
    });
  }, []);

  const applyProgrammaticBounds = useCallback(async (bounds: WindowBounds) => {
    const gen = ++programmaticBoundsGenRef.current;
    programmaticBoundsInFlightRef.current = true;
    hasPendingBoundsRef.current = false;
    if (boundsTimerRef.current !== null) {
      window.clearTimeout(boundsTimerRef.current);
      boundsTimerRef.current = null;
    }
    if (programmaticSettleTimerRef.current !== null) {
      window.clearTimeout(programmaticSettleTimerRef.current);
      programmaticSettleTimerRef.current = null;
    }

    try {
      await invoke("apply_window_bounds", {
        x: bounds.x,
        y: bounds.y,
        width: bounds.width,
        height: bounds.height,
      });
    } catch {
      // Ignore off-screen or transient window errors; settle timer still releases guard.
    } finally {
      if (gen === programmaticBoundsGenRef.current) {
        programmaticSettleTimerRef.current = window.setTimeout(() => {
          programmaticSettleTimerRef.current = null;
          if (gen !== programmaticBoundsGenRef.current) return;
          programmaticBoundsInFlightRef.current = false;
          if (suspendRef.current) return;
          const appWindow = getCurrentWindow();
          void Promise.all([appWindow.outerPosition(), appWindow.outerSize()])
            .then(([pos, size]) => {
              if (
                gen !== programmaticBoundsGenRef.current ||
                suspendRef.current ||
                programmaticBoundsInFlightRef.current ||
                hasPendingBoundsRef.current
              ) {
                return;
              }
              const settled: WindowBounds = {
                x: pos.x,
                y: pos.y,
                width: size.width,
                height: size.height,
              };
              if (isValidBounds(settled)) {
                lastUnlockedBoundsRef.current = settled;
              }
            })
            .catch(() => {});
        }, 120);
      }
    }
  }, []);

  // Flush any unsaved unlocked resize/move synchronously before suspending saves on Lock,
  // and seed `lastUnlockedBoundsRef` whenever returning to unlocked Edit Mode (deferring
  // one microtask so sibling effects calling `applyProgrammaticBounds` suppress stale reads).
  useEffect(() => {
    const wasSuspended = prevSuspendRef.current;
    prevSuspendRef.current = suspendBoundsSave;
    if (!loaded || !trackWindowBounds) return;

    if (!wasSuspended && suspendBoundsSave && hasPendingBoundsRef.current) {
      if (boundsTimerRef.current !== null) {
        window.clearTimeout(boundsTimerRef.current);
        boundsTimerRef.current = null;
      }
      hasPendingBoundsRef.current = false;
      const snapshot = lastUnlockedBoundsRef.current;
      if (snapshot && isValidBounds(snapshot)) {
        commitWindowBounds(snapshot);
      }
      return;
    }

    if (!suspendBoundsSave) {
      let active = true;
      void Promise.resolve().then(() => {
        if (!active || suspendRef.current || programmaticBoundsInFlightRef.current) return;
        const appWindow = getCurrentWindow();
        void Promise.all([appWindow.outerPosition(), appWindow.outerSize()])
          .then(([pos, size]) => {
            if (
              !active ||
              suspendRef.current ||
              programmaticBoundsInFlightRef.current ||
              hasPendingBoundsRef.current
            ) {
              return;
            }
            const current: WindowBounds = {
              x: pos.x,
              y: pos.y,
              width: size.width,
              height: size.height,
            };
            if (isValidBounds(current)) {
              lastUnlockedBoundsRef.current = current;
            }
          })
          .catch(() => {});
      });
      return () => {
        active = false;
      };
    }
  }, [loaded, trackWindowBounds, suspendBoundsSave, commitWindowBounds]);

  // Persist window position & size on move/resize (floating main overlay window only).
  useEffect(() => {
    if (!loaded || !trackWindowBounds) return;

    const appWindow = getCurrentWindow();
    let active = true;

    const scheduleBoundsSave = (
      posUpdate?: { x: number; y: number },
      sizeUpdate?: { width: number; height: number },
    ) => {
      if (!suspendRef.current && !programmaticBoundsInFlightRef.current) {
        const prev = lastUnlockedBoundsRef.current;
        if (prev || (posUpdate && sizeUpdate)) {
          const candidate: WindowBounds = {
            x: posUpdate?.x ?? prev!.x,
            y: posUpdate?.y ?? prev!.y,
            width: sizeUpdate?.width ?? prev!.width,
            height: sizeUpdate?.height ?? prev!.height,
          };
          if (isValidBounds(candidate)) {
            lastUnlockedBoundsRef.current = candidate;
          }
        }
        hasPendingBoundsRef.current = true;
        if (boundsTimerRef.current !== null) {
          window.clearTimeout(boundsTimerRef.current);
        }
        boundsTimerRef.current = window.setTimeout(async () => {
          boundsTimerRef.current = null;
          if (!active || suspendRef.current || programmaticBoundsInFlightRef.current) return;
          hasPendingBoundsRef.current = false;
          try {
            const [pos, size] = await Promise.all([
              appWindow.outerPosition(),
              appWindow.outerSize(),
            ]);
            if (!active || suspendRef.current || programmaticBoundsInFlightRef.current) return;
            const nextBounds: WindowBounds = {
              x: pos.x,
              y: pos.y,
              width: size.width,
              height: size.height,
            };
            if (!isValidBounds(nextBounds)) return;
            lastUnlockedBoundsRef.current = nextBounds;
            commitWindowBounds(nextBounds);
          } catch (err) {
            console.error("Failed to persist window bounds:", err);
          }
        }, 350);
      }

      if (repositionTimerRef.current !== null) {
        window.clearTimeout(repositionTimerRef.current);
      }
      repositionTimerRef.current = window.setTimeout(() => {
        if (active) {
          void invoke("reposition_settings_window").catch(() => {});
        }
      }, 120);
    };

    const unlistenMove = appWindow.onMoved((event) =>
      scheduleBoundsSave({ x: event.payload.x, y: event.payload.y }, undefined),
    );
    const unlistenResize = appWindow.onResized((event) =>
      scheduleBoundsSave(undefined, { width: event.payload.width, height: event.payload.height }),
    );

    return () => {
      active = false;
      if (boundsTimerRef.current !== null) {
        window.clearTimeout(boundsTimerRef.current);
      }
      if (repositionTimerRef.current !== null) {
        window.clearTimeout(repositionTimerRef.current);
      }
      if (programmaticSettleTimerRef.current !== null) {
        window.clearTimeout(programmaticSettleTimerRef.current);
      }
      void unlistenMove.then((fn) => fn());
      void unlistenResize.then((fn) => fn());
    };
  }, [loaded, trackWindowBounds, commitWindowBounds]);

  const updateSettings = useCallback(
    (patch: Partial<OverlaySettings>, opts?: UpdateSettingOptions) => {
      setSettings((prev) => ({ ...prev, ...patch }));

      const throttleMs = opts?.throttlePersistMs ?? 0;
      if (throttleMs > 0) {
        pendingEmitRef.current = { ...(pendingEmitRef.current ?? {}), ...patch };
        if (emitRafRef.current === null) {
          emitRafRef.current = window.requestAnimationFrame(() => {
            emitRafRef.current = null;
            flushPeerEmit();
          });
        }

        pendingStoreRef.current = { ...(pendingStoreRef.current ?? {}), ...patch };
        if (storeTimerRef.current !== null) {
          window.clearTimeout(storeTimerRef.current);
        }
        storeTimerRef.current = window.setTimeout(flushStoreWrites, throttleMs);
        return;
      }

      // Discrete update: merge any queued throttled changes and flush immediately.
      pendingEmitRef.current = { ...(pendingEmitRef.current ?? {}), ...patch };
      flushPeerEmit();

      pendingStoreRef.current = { ...(pendingStoreRef.current ?? {}), ...patch };
      flushStoreWrites();
    },
    [flushPeerEmit, flushStoreWrites],
  );

  const updateSetting = useCallback(
    <K extends keyof OverlaySettings>(
      key: K,
      value: OverlaySettings[K],
      opts?: UpdateSettingOptions,
    ) => {
      updateSettings({ [key]: value } as Partial<OverlaySettings>, opts);
    },
    [updateSettings],
  );

  const resetVisualSettings = useCallback(() => {
    const resetPatch: Partial<OverlaySettings> = {
      font: { ...DEFAULT_FONT },
      fontSize: DEFAULT_SETTINGS.fontSize,
      opacity: DEFAULT_SETTINGS.opacity,
      alignment: DEFAULT_SETTINGS.alignment,
      offsetMs: DEFAULT_SETTINGS.offsetMs,
      contextLineMode: DEFAULT_SETTINGS.contextLineMode,
      previousLineCount: DEFAULT_SETTINGS.previousLineCount,
      upcomingLineCount: DEFAULT_SETTINGS.upcomingLineCount,
      progressBar: { ...DEFAULT_PROGRESS_BAR },
      trackInfo: { ...DEFAULT_TRACK_INFO },
      theme: { ...DEFAULT_THEME },
      background: { ...DEFAULT_BACKGROUND },
      romanizationMode: DEFAULT_SETTINGS.romanizationMode,
      plainLyricsMode: DEFAULT_SETTINGS.plainLyricsMode,
      showInstrumental: DEFAULT_SETTINGS.showInstrumental,
      hideWhenNotPlaying: DEFAULT_SETTINGS.hideWhenNotPlaying,
      smoothTransitions: DEFAULT_SETTINGS.smoothTransitions,
      transitionStyle: DEFAULT_SETTINGS.transitionStyle,
    };

    updateSettings(resetPatch);
    void invoke("set_romanization_enabled", { enabled: false }).catch(() => {});
  }, [updateSettings]);

  return {
    settings,
    loaded,
    updateSetting,
    updateSettings,
    resetVisualSettings,
    applyProgrammaticBounds,
  };
}
