import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  EVENT_MODE_CHANGED,
  EVENT_OPEN_SETTINGS,
  type OverlayStatus,
} from "../types/overlay";

const DEFAULT_STATUS: OverlayStatus = {
  isLocked: true,
  isVisible: true,
  shortcut: "CommandOrControl+Shift+L",
  shortcutRegistered: false,
  shortcutError: null,
};

export function useOverlayMode() {
  const [status, setStatus] = useState<OverlayStatus>(DEFAULT_STATUS);
  const [settingsOpen, setSettingsOpen] = useState(false);

  useEffect(() => {
    let active = true;

    invoke<OverlayStatus>("get_overlay_status")
      .then((initial) => {
        if (active) setStatus(initial);
      })
      .catch((err) => {
        console.error("Failed to fetch initial overlay status:", err);
      });

    const unlistenMode = listen<OverlayStatus>(EVENT_MODE_CHANGED, (event) => {
      if (!active) return;
      setStatus(event.payload);
      if (event.payload.isLocked) {
        setSettingsOpen(false);
      }
    });

    const unlistenSettings = listen(EVENT_OPEN_SETTINGS, () => {
      if (active) setSettingsOpen(true);
    });

    return () => {
      active = false;
      unlistenMode.then((fn) => fn());
      unlistenSettings.then((fn) => fn());
    };
  }, []);

  const setLocked = useCallback(async (locked: boolean) => {
    const next = await invoke<OverlayStatus>("set_locked", { locked });
    setStatus(next);
    if (next.isLocked) {
      setSettingsOpen(false);
    }
  }, []);

  const toggleLocked = useCallback(async () => {
    const next = await invoke<OverlayStatus>("toggle_locked");
    setStatus(next);
    if (next.isLocked) {
      setSettingsOpen(false);
    }
  }, []);

  const hideOverlay = useCallback(async () => {
    const next = await invoke<OverlayStatus>("hide_overlay");
    setStatus(next);
  }, []);

  return {
    status,
    settingsOpen,
    setSettingsOpen,
    setLocked,
    toggleLocked,
    hideOverlay,
  };
}
