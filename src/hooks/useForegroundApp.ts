import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  EVENT_FOREGROUND_CHANGED,
  type ForegroundApp,
} from "../types/media";

export function useForegroundApp(enabled = true) {
  const [foreground, setForeground] = useState<ForegroundApp | null>(null);

  useEffect(() => {
    if (!enabled) return;
    let active = true;

    invoke<ForegroundApp | null>("get_foreground_app")
      .then((initial) => {
        if (active) setForeground(initial);
      })
      .catch(() => {});

    const unlisten = listen<ForegroundApp>(EVENT_FOREGROUND_CHANGED, (event) => {
      if (active) setForeground(event.payload);
    });

    return () => {
      active = false;
      void unlisten.then((fn) => fn());
    };
  }, [enabled]);

  return foreground;
}
