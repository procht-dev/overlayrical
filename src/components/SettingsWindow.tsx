import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { AppWindow, GripHorizontal, ListMusic, RotateCcw, Settings, X } from "lucide-react";
import { useSettings } from "../hooks/useSettings";
import { useUpdater } from "../hooks/useUpdater";
import {
  EVENT_SETTINGS_TAB,
  EVENT_SETTINGS_VISIBILITY,
  type SettingsTab as SettingsTabId,
} from "../types/overlay";
import { AppsTab } from "./settings/AppsTab";
import { LyricsTab } from "./settings/LyricsTab";
import { SettingsTab } from "./settings/SettingsTab";
import { UpdateBanner } from "./settings/UpdateBanner";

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
  const { update, checkForUpdates, installUpdate, dismissVersion } = useUpdater(windowVisible);
  const [confirmResetOpen, setConfirmResetOpen] = useState(false);
  const confirmResetOpenRef = useRef(false);
  confirmResetOpenRef.current = confirmResetOpen;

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
      const visible = Boolean(event.payload);
      setWindowVisible(visible);
      if (!visible) {
        setConfirmResetOpen(false);
      }
    });

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (confirmResetOpenRef.current) {
          e.preventDefault();
          setConfirmResetOpen(false);
          return;
        }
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
    setConfirmResetOpen(false);
    setActiveTab(tab);
    void invoke("set_settings_tab", { tab }).catch(() => {});
  }, []);

  const handleConfirmReset = useCallback(() => {
    resetVisualSettings();
    setConfirmResetOpen(false);
  }, [resetVisualSettings]);

  const handleCheckForUpdates = useCallback(() => {
    void checkForUpdates(true);
  }, [checkForUpdates]);

  const handleInstallUpdate = useCallback(() => {
    void installUpdate();
  }, [installUpdate]);

  const handleSkipUpdate = useCallback(
    (version: string) => {
      updateSetting("skippedUpdateVersion", version);
      void dismissVersion(version);
    },
    [updateSetting, dismissVersion],
  );

  const switchToLyrics = useCallback(() => {
    switchTab("lyrics");
  }, [switchTab]);

  const closeWindow = useCallback(() => {
    void invoke("close_settings_window");
  }, []);

  return (
    <main className="h-full w-full bg-transparent p-1">
      <div className="relative flex h-full w-full flex-col overflow-hidden rounded-xl border border-white/20 bg-neutral-950/95 text-xs text-white shadow-2xl backdrop-blur-md">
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
                onClick={() => setConfirmResetOpen(true)}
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

        {/* Non-intrusive Update Banner shown inside Settings when an update is available/downloading */}
        {windowVisible && activeTab === "settings" && (
          <UpdateBanner
            update={update}
            onInstall={handleInstallUpdate}
            onSkip={handleSkipUpdate}
          />
        )}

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
              updateState={update}
              onCheckForUpdates={handleCheckForUpdates}
              onSwitchToLyrics={switchToLyrics}
            />
          ))}

        {/* Reset Confirmation Modal */}
        {confirmResetOpen && (
          <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="reset-confirm-title"
            className="absolute inset-0 z-40 flex items-center justify-center bg-black/70 p-4 backdrop-blur-xs"
            onClick={() => setConfirmResetOpen(false)}
          >
            <div
              className="w-full max-w-[260px] space-y-3 rounded-xl border border-white/15 bg-neutral-900/95 p-3.5 shadow-2xl"
              onClick={(e) => e.stopPropagation()}
            >
              <div className="flex items-start gap-2">
                <span className="mt-0.5 inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-md border border-rose-400/30 bg-rose-500/15 text-rose-300">
                  <RotateCcw className="h-3.5 w-3.5" />
                </span>
                <div className="space-y-1">
                  <h2 id="reset-confirm-title" className="text-[12px] font-semibold text-white">
                    Reset visual settings?
                  </h2>
                  <p className="text-[10px] leading-relaxed text-white/65">
                    Restores fonts, colors, background, track info, progress bar, transitions, and
                    global offset to defaults.
                  </p>
                  <p className="text-[9.5px] leading-relaxed text-white/45">
                    Your hotkey, app rules, per-track offsets, and Windows startup setting will be
                    kept.
                  </p>
                </div>
              </div>

              <div className="flex items-center justify-end gap-1.5 pt-0.5">
                <button
                  type="button"
                  autoFocus
                  onClick={() => setConfirmResetOpen(false)}
                  className="cursor-pointer rounded border border-white/15 bg-white/5 px-2.5 py-1 text-[10px] font-medium text-white/75 transition-colors hover:bg-white/15 hover:text-white"
                >
                  Cancel
                </button>
                <button
                  type="button"
                  onClick={handleConfirmReset}
                  className="cursor-pointer rounded border border-rose-400/45 bg-rose-500/25 px-2.5 py-1 text-[10px] font-medium text-rose-100 transition-colors hover:bg-rose-500/40 hover:text-white"
                >
                  Reset Settings
                </button>
              </div>
            </div>
          </div>
        )}
      </div>
    </main>
  );
}
