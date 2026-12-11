import { memo, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { UpdateSettingOptions } from "../../hooks/useSettings";
import type { DockMode, OverlaySettings, TextAlignment } from "../../types/settings";

const SLIDER_THROTTLE: UpdateSettingOptions = { throttlePersistMs: 150 };

interface DockingSectionProps {
  dockMode: DockMode;
  taskbarAlign: TextAlignment;
  taskbarWidth: number;
  updateSetting: <K extends keyof OverlaySettings>(
    key: K,
    value: OverlaySettings[K],
    opts?: UpdateSettingOptions,
  ) => void;
}

export const DockingSection = memo(function DockingSection({
  dockMode,
  taskbarAlign,
  taskbarWidth,
  updateSetting,
}: DockingSectionProps) {
  const dockTimerRef = useRef<number | null>(null);
  const pendingDockRef = useRef<{ align: TextAlignment; width: number } | null>(null);

  useEffect(() => {
    return () => {
      if (dockTimerRef.current !== null) {
        window.clearTimeout(dockTimerRef.current);
        dockTimerRef.current = null;
      }
      if (pendingDockRef.current) {
        const { align, width } = pendingDockRef.current;
        pendingDockRef.current = null;
        void invoke("apply_dock_mode", {
          mode: "taskbar",
          align,
          widthLogical: width,
        }).catch(() => {});
      }
    };
  }, []);

  const setDockMode = (mode: DockMode, align = taskbarAlign, width = taskbarWidth) => {
    if (dockTimerRef.current !== null) {
      window.clearTimeout(dockTimerRef.current);
      dockTimerRef.current = null;
    }
    pendingDockRef.current = null;
    updateSetting("dockMode", mode);
    void invoke("apply_dock_mode", {
      mode,
      align,
      widthLogical: width,
    }).catch((err) => console.error("Failed to apply dock mode:", err));
  };

  const updateTaskbarAlign = (align: TextAlignment) => {
    updateSetting("taskbarAlign", align);
    if (dockMode === "taskbar") {
      void invoke("apply_dock_mode", {
        mode: "taskbar",
        align,
        widthLogical: taskbarWidth,
      }).catch(() => {});
    }
  };

  const updateTaskbarWidth = (width: number) => {
    updateSetting("taskbarWidth", width, SLIDER_THROTTLE);
    if (dockMode !== "taskbar") return;

    // Throttle Win32 resize + settings-reposition calls while dragging the width slider.
    pendingDockRef.current = { align: taskbarAlign, width };
    if (dockTimerRef.current === null) {
      dockTimerRef.current = window.setTimeout(() => {
        dockTimerRef.current = null;
        const latest = pendingDockRef.current;
        pendingDockRef.current = null;
        if (latest) {
          void invoke("apply_dock_mode", {
            mode: "taskbar",
            align: latest.align,
            widthLogical: latest.width,
          }).catch(() => {});
        }
      }, 60);
    }
  };

  return (
    <section className="space-y-2 border-t border-white/10 pt-2.5">
      <div className="flex items-center justify-between">
        <span className="font-medium text-white/80">Docking Mode</span>
        <div className="inline-flex gap-1 text-[10px]">
          <button
            type="button"
            onClick={() => setDockMode("floating")}
            className={`rounded border px-2 py-0.5 transition-colors ${
              dockMode === "floating"
                ? "border-sky-400/50 bg-sky-500/25 text-sky-100"
                : "border-white/15 bg-white/5 text-white/60 hover:text-white"
            }`}
          >
            Floating
          </button>
          <button
            type="button"
            onClick={() => setDockMode("taskbar")}
            className={`rounded border px-2 py-0.5 transition-colors ${
              dockMode === "taskbar"
                ? "border-sky-400/50 bg-sky-500/25 text-sky-100"
                : "border-white/15 bg-white/5 text-white/60 hover:text-white"
            }`}
          >
            Taskbar Strip
          </button>
        </div>
      </div>

      {dockMode === "taskbar" && (
        <div className="space-y-1.5 rounded border border-white/10 bg-black/25 p-2 text-[10px]">
          <div className="flex items-center justify-between">
            <span className="text-white/65">Strip Position</span>
            <div className="inline-flex gap-1">
              {(["left", "center", "right"] as const).map((al) => (
                <button
                  key={al}
                  type="button"
                  onClick={() => updateTaskbarAlign(al)}
                  className={`rounded border px-2 py-0.5 capitalize transition-colors ${
                    taskbarAlign === al
                      ? "border-sky-400/50 bg-sky-500/25 text-sky-100"
                      : "border-white/15 bg-white/5 text-white/60 hover:text-white"
                  }`}
                >
                  {al}
                </button>
              ))}
            </div>
          </div>
          <div>
            <div className="mb-0.5 flex items-center justify-between">
              <span className="text-white/65">Strip Width</span>
              <span className="font-mono text-sky-300">{taskbarWidth}px</span>
            </div>
            <input
              type="range"
              min={300}
              max={880}
              step={20}
              value={taskbarWidth}
              onChange={(e) => updateTaskbarWidth(Number(e.target.value))}
              className="h-1.5 w-full cursor-pointer accent-sky-400"
            />
          </div>
        </div>
      )}
    </section>
  );
});
