import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { LazyStore } from "@tauri-apps/plugin-store";
import {
  DEFAULT_SETTINGS,
  SETTINGS_STORE_FILE,
  type OverlaySettings,
  type WindowBounds,
} from "../types/settings";

const store = new LazyStore(SETTINGS_STORE_FILE, { autoSave: 250 });

function isValidBounds(bounds: WindowBounds): boolean {
  return (
    Number.isFinite(bounds.x) &&
    Number.isFinite(bounds.y) &&
    bounds.x > -20000 &&
    bounds.y > -20000 &&
    bounds.width >= 200 &&
    bounds.height >= 80
  );
}

export function useSettings() {
  const [settings, setSettings] = useState<OverlaySettings>(DEFAULT_SETTINGS);
  const [loaded, setLoaded] = useState(false);
  const boundsTimerRef = useRef<number | null>(null);

  useEffect(() => {
    let active = true;

    async function hydrate() {
      try {
        await store.init();
        const entries = await store.entries<unknown>();
        if (!active) return;

        const restored: Partial<OverlaySettings> = {};
        for (const [key, value] of entries) {
          if (key in DEFAULT_SETTINGS && value !== undefined) {
            (restored as Record<string, unknown>)[key] = value;
          }
        }
        setSettings((prev) => ({ ...prev, ...restored }));
      } catch (err) {
        console.error("Failed to load settings store:", err);
      } finally {
        if (active) setLoaded(true);
      }
    }

    void hydrate();

    return () => {
      active = false;
    };
  }, []);

  // Persist window position & size on move/resize (debounced 350ms).
  useEffect(() => {
    if (!loaded) return;

    const appWindow = getCurrentWindow();
    let active = true;

    const scheduleBoundsSave = () => {
      if (boundsTimerRef.current !== null) {
        window.clearTimeout(boundsTimerRef.current);
      }
      boundsTimerRef.current = window.setTimeout(async () => {
        if (!active) return;
        try {
          const [pos, size] = await Promise.all([
            appWindow.outerPosition(),
            appWindow.outerSize(),
          ]);
          const nextBounds: WindowBounds = {
            x: pos.x,
            y: pos.y,
            width: size.width,
            height: size.height,
          };
          if (!isValidBounds(nextBounds)) return;
          setSettings((prev) => ({ ...prev, windowBounds: nextBounds }));
          await store.set("windowBounds", nextBounds);
        } catch (err) {
          console.error("Failed to persist window bounds:", err);
        }
      }, 350);
    };

    const unlistenMove = appWindow.onMoved(scheduleBoundsSave);
    const unlistenResize = appWindow.onResized(scheduleBoundsSave);

    return () => {
      active = false;
      if (boundsTimerRef.current !== null) {
        window.clearTimeout(boundsTimerRef.current);
      }
      void unlistenMove.then((fn) => fn());
      void unlistenResize.then((fn) => fn());
    };
  }, [loaded]);

  const updateSetting = useCallback(
    <K extends keyof OverlaySettings>(key: K, value: OverlaySettings[K]) => {
      setSettings((prev) => ({ ...prev, [key]: value }));
      void store.set(key, value).catch((err) => {
        console.error(`Failed to persist setting '${key}':`, err);
      });
    },
    [],
  );

  const resetVisualSettings = useCallback(() => {
    const keys: Array<keyof OverlaySettings> = [
      "fontSize",
      "opacity",
      "alignment",
      "offsetMs",
      "showAdjacentLines",
      "plainLyricsMode",
      "showInstrumental",
    ];
    setSettings((prev) => ({
      ...prev,
      fontSize: DEFAULT_SETTINGS.fontSize,
      opacity: DEFAULT_SETTINGS.opacity,
      alignment: DEFAULT_SETTINGS.alignment,
      offsetMs: DEFAULT_SETTINGS.offsetMs,
      showAdjacentLines: DEFAULT_SETTINGS.showAdjacentLines,
      plainLyricsMode: DEFAULT_SETTINGS.plainLyricsMode,
      showInstrumental: DEFAULT_SETTINGS.showInstrumental,
    }));
    for (const key of keys) {
      void store.set(key, DEFAULT_SETTINGS[key]);
    }
  }, []);

  return {
    settings,
    loaded,
    updateSetting,
    resetVisualSettings,
  };
}
