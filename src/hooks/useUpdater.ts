import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  DEFAULT_UPDATE_STATE,
  EVENT_UPDATER_STATE,
  type UpdateState,
} from "../types/updater";

export function useUpdater(enabled = true) {
  const [update, setUpdate] = useState<UpdateState>(DEFAULT_UPDATE_STATE);

  useEffect(() => {
    if (!enabled) return;
    let active = true;

    invoke<UpdateState>("get_update_state")
      .then((initial) => {
        if (active) setUpdate(initial);
      })
      .catch(() => {});

    const unlisten = listen<UpdateState>(EVENT_UPDATER_STATE, (event) => {
      if (active && event.payload) {
        setUpdate(event.payload);
      }
    });

    return () => {
      active = false;
      void unlisten.then((fn) => fn());
    };
  }, [enabled]);

  const checkForUpdates = useCallback(async (manual = true) => {
    try {
      const next = await invoke<UpdateState>("check_for_updates", { manual });
      setUpdate(next);
    } catch {
      // Backend emits structured UpdateState errors when manual === true
    }
  }, []);

  const installUpdate = useCallback(async () => {
    try {
      await invoke("install_available_update");
    } catch {
      // Backend emits error phase in updater://state-changed
    }
  }, []);

  const dismissVersion = useCallback(async (version: string) => {
    try {
      const next = await invoke<UpdateState>("dismiss_update_version", { version });
      setUpdate(next);
    } catch {
      // Ignore dismiss failures
    }
  }, []);

  return {
    update,
    checkForUpdates,
    installUpdate,
    dismissVersion,
  };
}
