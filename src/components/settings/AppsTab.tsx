import { memo, useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Ban, RefreshCw, Save, Trash2, X } from "lucide-react";
import { useForegroundApp } from "../../hooks/useForegroundApp";
import type { UpdateSettingOptions } from "../../hooks/useSettings";
import type { AppProfileOverride, OverlaySettings, WindowBounds } from "../../types/settings";
import { normalizeProcessName } from "../../utils/profiles";

interface AppsTabProps {
  settings: OverlaySettings;
  updateSetting: <K extends keyof OverlaySettings>(
    key: K,
    value: OverlaySettings[K],
    opts?: UpdateSettingOptions,
  ) => void;
}

export const AppsTab = memo(function AppsTab({ settings, updateSetting }: AppsTabProps) {
  const foreground = useForegroundApp(true);
  const [runningApps, setRunningApps] = useState<string[]>([]);
  const [loadingApps, setLoadingApps] = useState(false);
  const [appTargetInput, setAppTargetInput] = useState("");

  const refreshRunningApps = useCallback(async () => {
    setLoadingApps(true);
    try {
      const list = await invoke<string[]>("list_running_apps");
      setRunningApps(list);
    } catch {
      setRunningApps([]);
    } finally {
      setLoadingApps(false);
    }
  }, []);

  useEffect(() => {
    void refreshRunningApps();
  }, [refreshRunningApps]);

  const addBlacklistApp = (rawName: string) => {
    const proc = normalizeProcessName(rawName);
    if (!proc) return;
    if (!settings.blacklistedApps.includes(proc)) {
      updateSetting("blacklistedApps", [...settings.blacklistedApps, proc]);
    }
    setAppTargetInput("");
  };

  const removeBlacklistApp = (proc: string) => {
    updateSetting(
      "blacklistedApps",
      settings.blacklistedApps.filter((item) => item !== proc),
    );
  };

  const saveProfileForApp = async (rawName: string) => {
    const proc = normalizeProcessName(rawName);
    if (!proc) return;

    let liveBounds = settings.windowBounds;
    if (settings.dockMode === "floating") {
      try {
        const fetched = await invoke<WindowBounds | null>("get_main_window_bounds");
        if (fetched) liveBounds = fetched;
      } catch {
        // Fallback to synced settings.windowBounds
      }
    }

    const profile: AppProfileOverride = {
      windowBounds: liveBounds,
      dockMode: settings.dockMode,
      fontSize: settings.fontSize,
      opacity: settings.opacity,
      alignment: settings.alignment,
      contextLineMode: settings.contextLineMode,
    };
    updateSetting("appProfiles", {
      ...settings.appProfiles,
      [proc]: profile,
    });
    setAppTargetInput("");
  };

  const deleteProfileForApp = (proc: string) => {
    const next = { ...settings.appProfiles };
    delete next[proc];
    updateSetting("appProfiles", next);
  };

  return (
    <div className="lyric-scrollbar flex-1 space-y-3 overflow-y-auto p-3 text-[11px] text-white/85">
      {/* Active Foreground App Readout */}
      <section className="rounded border border-white/10 bg-white/5 p-2 text-[10px]">
        <div className="flex items-center justify-between">
          <span className="text-white/60">Last Active App</span>
          <span className="font-mono text-sky-300">
            {foreground?.processName ?? "None detected"}
          </span>
        </div>
        {foreground?.windowTitle && (
          <p className="mt-0.5 truncate text-[9px] text-white/45">{foreground.windowTitle}</p>
        )}
      </section>

      {/* Target App Picker */}
      <section className="space-y-1.5">
        <div className="flex items-center justify-between">
          <span className="font-medium text-white/80">Choose Application (.exe)</span>
          <button
            type="button"
            onClick={() => void refreshRunningApps()}
            disabled={loadingApps}
            className="inline-flex items-center gap-1 rounded bg-white/10 px-1.5 py-0.5 text-[10px] text-white/75 hover:bg-white/20"
          >
            <RefreshCw className={`h-2.5 w-2.5 ${loadingApps ? "animate-spin" : ""}`} />
            Refresh
          </button>
        </div>

        <div className="flex items-center gap-1">
          <input
            type="text"
            value={appTargetInput}
            onChange={(e) => setAppTargetInput(e.target.value)}
            placeholder="e.g. valorant-win64-shipping.exe or obs64.exe"
            className="min-w-0 flex-1 rounded border border-white/15 bg-black/40 px-2 py-1 font-mono text-[10px] text-white outline-none focus:border-sky-400"
          />
        </div>

        {runningApps.length > 0 && (
          <select
            value=""
            onChange={(e) => {
              if (e.target.value) setAppTargetInput(e.target.value);
            }}
            className="w-full rounded border border-white/15 bg-neutral-900 px-2 py-1 font-mono text-[10px] text-white/85 outline-none focus:border-sky-400"
          >
            <option value="">Pick from running windows...</option>
            {runningApps.map((appName) => (
              <option key={appName} value={appName}>
                {appName}
              </option>
            ))}
          </select>
        )}

        <div className="grid grid-cols-2 gap-1.5 pt-0.5 text-[10px]">
          <button
            type="button"
            disabled={!appTargetInput.trim()}
            onClick={() => addBlacklistApp(appTargetInput)}
            className="inline-flex items-center justify-center gap-1 rounded border border-rose-400/40 bg-rose-500/20 px-2 py-1.5 font-medium text-rose-200 hover:bg-rose-500/35 disabled:opacity-40"
          >
            <Ban className="h-3 w-3" />
            Blacklist (Hide)
          </button>
          <button
            type="button"
            disabled={!appTargetInput.trim()}
            onClick={() => void saveProfileForApp(appTargetInput)}
            className="inline-flex items-center justify-center gap-1 rounded border border-sky-400/40 bg-sky-500/20 px-2 py-1.5 font-medium text-sky-100 hover:bg-sky-500/35 disabled:opacity-40"
          >
            <Save className="h-3 w-3" />
            Save Layout Profile
          </button>
        </div>
        <p className="text-[9px] text-white/45">
          Layout profiles capture your current overlay position, dock mode, font size, opacity,
          alignment, and line mode for that app.
        </p>
      </section>

      {/* Blacklisted Apps */}
      <section className="space-y-1.5 border-t border-white/10 pt-2.5">
        <span className="block font-medium text-white/80">
          App Blacklist ({settings.blacklistedApps.length})
        </span>
        {settings.blacklistedApps.length === 0 ? (
          <p className="text-[10px] text-white/45">
            No blacklisted apps. Overlay stays visible over all Borderless Windowed apps.
          </p>
        ) : (
          <div className="flex flex-wrap gap-1">
            {settings.blacklistedApps.map((proc) => (
              <span
                key={proc}
                className="inline-flex items-center gap-1 rounded border border-rose-400/30 bg-rose-500/15 px-2 py-0.5 font-mono text-[10px] text-rose-200"
              >
                {proc}
                <button
                  type="button"
                  onClick={() => removeBlacklistApp(proc)}
                  className="text-rose-200/70 hover:text-white"
                >
                  <X className="h-2.5 w-2.5" />
                </button>
              </span>
            ))}
          </div>
        )}
      </section>

      {/* Saved Per-App Layout Profiles */}
      <section className="space-y-1.5 border-t border-white/10 pt-2.5">
        <span className="block font-medium text-white/80">
          Per-App Profiles ({Object.keys(settings.appProfiles).length})
        </span>
        {Object.keys(settings.appProfiles).length === 0 ? (
          <p className="text-[10px] text-white/45">
            No per-app profiles saved yet. Position &amp; style the overlay, pick a game or app
            above, and click Save Layout Profile.
          </p>
        ) : (
          <div className="space-y-1.5">
            {Object.entries(settings.appProfiles).map(([proc, prof]) => (
              <div
                key={proc}
                className="flex items-center justify-between rounded border border-white/10 bg-white/5 px-2 py-1.5 text-[10px]"
              >
                <div className="min-w-0">
                  <p className="truncate font-mono font-medium text-sky-200">{proc}</p>
                  <p className="truncate text-[9px] text-white/50">
                    {prof.dockMode ?? "floating"} • {prof.fontSize ?? settings.fontSize}px •{" "}
                    {prof.alignment ?? "center"} • {prof.contextLineMode ?? "both"}
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => deleteProfileForApp(proc)}
                  title={`Delete profile for ${proc}`}
                  className="rounded p-1 text-white/50 hover:bg-white/10 hover:text-rose-300"
                >
                  <Trash2 className="h-3 w-3" />
                </button>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
});
