import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { AppWindow, GripHorizontal, ListMusic, RotateCcw, Settings, X } from "lucide-react";
import { useSettings } from "../hooks/useSettings";
import {
  EVENT_SETTINGS_TAB,
  EVENT_SETTINGS_VISIBILITY,
  type SettingsTab as SettingsTabId,
} from "../types/overlay";
import { AppsTab } from "./settings/AppsTab";
import { LyricsTab } from "./settings/LyricsTab";
import { SettingsTab } from "./settings/SettingsTab";

/**
 * Detached Settings / Apps / Lyrics shell.
 * Tab bodies unmount whenever the window is hidden (`windowVisible === false`),
 * releasing all live IPC listeners until the panel is opened again.
 */
export function SettingsWindow() {
  const { settings, updateSetting, resetVisualSettings } = useSettings({
    trackWindowBounds: false,
  });

  const [activeTab, setActiveTab] = useState<SettingsTabId>("settings");
  const [windowVisible, setWindowVisible] = useState(true);

  useEffect(() => {
    let active = true;

    invoke<string>("get_settings_tab")
      .then((tab) => {
        if (active && (tab === "settings" || tab === "apps" || tab === "lyrics")) {
          setActiveTab(tab);
        }
      })
      .catch(() => {});

    const unlistenTab = listen<string>(EVENT_SETTINGS_TAB, (event) => {
      if (!active) return;
      if (
        event.payload === "settings" ||
        event.payload === "apps" ||
        event.payload === "lyrics"
      ) {
        setActiveTab(event.payload);
      }
    });

    const unlistenVisibility = listen<boolean>(EVENT_SETTINGS_VISIBILITY, (event) => {
      if (!active) return;
      setWindowVisible(Boolean(event.payload));
    });

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        void invoke("close_settings_window");
      }
    };
    window.addEventListener("keydown", onKeyDown);

    return () => {
      active = false;
      window.removeEventListener("keydown", onKeyDown);
      void unlistenTab.then((fn) => fn());
      void unlistenVisibility.then((fn) => fn());
    };
  }, []);

  const switchTab = useCallback((tab: SettingsTabId) => {
    setActiveTab(tab);
    void invoke("set_settings_tab", { tab }).catch(() => {});
  }, []);

  const switchToLyrics = useCallback(() => {
    switchTab("lyrics");
  }, [switchTab]);

  const closeWindow = useCallback(() => {
    void invoke("close_settings_window");
  }, []);

  return (
    <main className="h-full w-full bg-transparent p-1">
      <div className="flex h-full w-full flex-col overflow-hidden rounded-xl border border-white/20 bg-neutral-950/95 text-xs text-white shadow-2xl backdrop-blur-md">
        {/* Top Header: isolated tab/action buttons with sibling drag zones */}
        <header className="flex h-9 shrink-0 items-center justify-between gap-1 border-b border-white/10 px-2">
          <div className="flex h-full items-center gap-1">
            <div
              data-tauri-drag-region
              title="Drag to move Settings window"
              className="flex h-full cursor-move items-center pr-0.5"
            >
              <GripHorizontal className="pointer-events-none h-3.5 w-3.5 text-sky-400" />
            </div>
            <div
              className="relative z-20 flex shrink-0 items-center gap-1"
              onMouseDown={(e) => e.stopPropagation()}
            >
              <button
                type="button"
                onClick={() => switchTab("settings")}
                className={`inline-flex cursor-pointer items-center gap-1 rounded px-2 py-0.5 text-[11px] font-medium transition-colors ${
                  activeTab === "settings"
                    ? "bg-sky-500/30 text-sky-100"
                    : "text-white/65 hover:bg-white/10 hover:text-white"
                }`}
              >
                <Settings className="h-3 w-3" />
                Settings
              </button>
              <button
                type="button"
                onClick={() => switchTab("apps")}
                className={`inline-flex cursor-pointer items-center gap-1 rounded px-2 py-0.5 text-[11px] font-medium transition-colors ${
                  activeTab === "apps"
                    ? "bg-sky-500/30 text-sky-100"
                    : "text-white/65 hover:bg-white/10 hover:text-white"
                }`}
              >
                <AppWindow className="h-3 w-3" />
                Apps
              </button>
              <button
                type="button"
                onClick={() => switchTab("lyrics")}
                className={`inline-flex cursor-pointer items-center gap-1 rounded px-2 py-0.5 text-[11px] font-medium transition-colors ${
                  activeTab === "lyrics"
                    ? "bg-sky-500/30 text-sky-100"
                    : "text-white/65 hover:bg-white/10 hover:text-white"
                }`}
              >
                <ListMusic className="h-3 w-3" />
                Lyrics
              </button>
            </div>
          </div>

          <div
            data-tauri-drag-region
            title="Drag to move Settings window"
            className="h-full min-w-[16px] flex-1 cursor-move"
          />

          <div
            className="relative z-20 flex shrink-0 items-center gap-0.5"
            onMouseDown={(e) => e.stopPropagation()}
          >
            {activeTab === "settings" && (
              <button
                type="button"
                onClick={resetVisualSettings}
                title="Reset visual, font, color, background, progress, and timing settings"
                className="cursor-pointer rounded p-1 text-white/60 transition-colors hover:bg-white/10 hover:text-white"
              >
                <RotateCcw className="h-3.5 w-3.5" />
              </button>
            )}
            <button
              type="button"
              onClick={closeWindow}
              title="Close (Esc)"
              className="cursor-pointer rounded p-1 text-white/60 transition-colors hover:bg-white/10 hover:text-white"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </header>

        {/* Tab Body: mounted strictly while window is visible so hidden webview holds 0 active hooks */}
        {windowVisible &&
          (activeTab === "lyrics" ? (
            <LyricsTab />
          ) : activeTab === "apps" ? (
            <AppsTab settings={settings} updateSetting={updateSetting} />
          ) : (
            <SettingsTab
              settings={settings}
              updateSetting={updateSetting}
              onSwitchToLyrics={switchToLyrics}
            />
          ))}
      </div>
    </main>
  );
}
