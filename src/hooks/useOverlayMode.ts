import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  EVENT_MODE_CHANGED,
  type OverlayStatus,
  type SettingsTab,
} from "../types/overlay";

const DEFAULT_STATUS: OverlayStatus = {
  isLocked: true,
  isVisible: true,
  shortcut: "CommandOrControl+Shift+L",
  shortcutRegistered: false,
  shortcutError: null,
};

export function useOverlayMode(enabled = true) {
  const [status, setStatus] = useState<OverlayStatus>(DEFAULT_STATUS);
  const [actionError, setActionError] = useState<string | null>(null);
  const errorTimerRef = useRef<number | null>(null);

  const reportError = useCallback((label: string, err: unknown) => {
    const msg = `${label}: ${err instanceof Error ? err.message : String(err)}`;
    console.error(msg);
    setActionError(msg);
    if (errorTimerRef.current !== null) {
      window.clearTimeout(errorTimerRef.current);
    }
    errorTimerRef.current = window.setTimeout(() => {
      setActionError(null);
    }, 5000);
  }, []);

  useEffect(() => {
    if (!enabled) return;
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
    });

    return () => {
      active = false;
      if (errorTimerRef.current !== null) {
        window.clearTimeout(errorTimerRef.current);
      }
      void unlistenMode.then((fn) => fn());
    };
  }, [enabled]);

  const setLocked = useCallback(
    async (locked: boolean) => {
      try {
        const next = await invoke<OverlayStatus>("set_locked", { locked });
        setStatus(next);
        setActionError(null);
      } catch (err) {
        reportError("Lock toggle failed", err);
      }
    },
    [reportError],
  );

  const toggleLocked = useCallback(async () => {
    try {
      const next = await invoke<OverlayStatus>("toggle_locked");
      setStatus(next);
      setActionError(null);
    } catch (err) {
      reportError("Lock toggle failed", err);
    }
  }, [reportError]);

  const hideOverlay = useCallback(async () => {
    try {
      const next = await invoke<OverlayStatus>("hide_overlay");
      setStatus(next);
      setActionError(null);
    } catch (err) {
      reportError("Hide failed", err);
    }
  }, [reportError]);

  const toggleSettingsWindow = useCallback(
    async (tab: SettingsTab = "settings") => {
      try {
        await invoke<boolean>("toggle_settings_window", { tab });
        setActionError(null);
      } catch (err) {
        reportError("Settings panel failed", err);
      }
    },
    [reportError],
  );

  return {
    status,
    actionError,
    setLocked,
    toggleLocked,
    hideOverlay,
    toggleSettingsWindow,
  };
}
