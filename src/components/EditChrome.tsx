import { memo, type MouseEvent, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  AlertTriangle,
  EyeOff,
  GripHorizontal,
  ListMusic,
  Lock,
  Settings,
} from "lucide-react";
import type { OverlayStatus, SettingsTab } from "../types/overlay";

interface EditChromeProps {
  status: OverlayStatus;
  isTaskbarStrip?: boolean;
  actionError?: string | null;
  onOpenPanel: (tab: SettingsTab) => void;
  onLock: () => void;
  onHide: () => void;
  children: ReactNode;
}

type ResizeDir =
  | "East"
  | "North"
  | "NorthEast"
  | "NorthWest"
  | "South"
  | "SouthEast"
  | "SouthWest"
  | "West";

function handleResizeMouseDown(e: MouseEvent, direction: ResizeDir) {
  if (e.button !== 0) return;
  e.preventDefault();
  e.stopPropagation();
  void getCurrentWindow().startResizeDragging(direction);
}

function formatShortcutLabel(shortcut: string): string {
  return shortcut.replace("CommandOrControl", "Ctrl");
}

export const EditChrome = memo(function EditChrome({
  status,
  isTaskbarStrip = false,
  actionError = null,
  onOpenPanel,
  onLock,
  onHide,
  children,
}: EditChromeProps) {
  const actionButtons = (
    <div
      className="relative z-20 flex shrink-0 items-center gap-1"
      onMouseDown={(e) => e.stopPropagation()}
    >
      {!status.shortcutRegistered && (
        <span
          title={status.shortcutError ?? "Global shortcut unavailable"}
          className="mr-0.5 inline-flex items-center gap-1 rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] text-amber-300"
        >
          <AlertTriangle className="h-3 w-3 shrink-0" />
          <span className="hidden @[520px]:inline">Hotkey Conflict</span>
        </span>
      )}

      <button
        type="button"
        onClick={() => onOpenPanel("lyrics")}
        title="Switch Lyrics / Search LRCLIB"
        className="inline-flex cursor-pointer items-center gap-1 rounded px-1.5 py-0.5 text-[11px] text-white/80 transition-colors hover:bg-white/15 hover:text-white"
      >
        <ListMusic className="h-3.5 w-3.5 shrink-0" />
        <span className="hidden @[310px]:inline">Lyrics</span>
      </button>

      <button
        type="button"
        onClick={() => onOpenPanel("settings")}
        title="Overlay Settings (opens detached panel)"
        aria-label="Open Settings"
        className="cursor-pointer rounded p-1 text-white/80 transition-colors hover:bg-white/15 hover:text-white"
      >
        <Settings className="h-3.5 w-3.5 shrink-0" />
      </button>

      <button
        type="button"
        onClick={onHide}
        title="Hide Overlay (restore via System Tray)"
        aria-label="Hide Overlay"
        className="cursor-pointer rounded p-1 text-white/80 transition-colors hover:bg-white/15 hover:text-white"
      >
        <EyeOff className="h-3.5 w-3.5 shrink-0" />
      </button>

      <button
        type="button"
        onClick={onLock}
        title={`Lock Overlay (${formatShortcutLabel(status.shortcut)})`}
        className="inline-flex cursor-pointer items-center gap-1 rounded bg-sky-500/25 px-2 py-0.5 text-[11px] font-medium text-sky-200 transition-colors hover:bg-sky-500/45"
      >
        <Lock className="h-3 w-3 shrink-0" />
        <span className="hidden @[310px]:inline">Lock</span>
      </button>
    </div>
  );

  // Compact single-row edit bar when docked to the Windows taskbar so buttons never clip vertically.
  if (isTaskbarStrip) {
    return (
      <div className="@container relative flex h-full w-full items-center justify-between gap-2 overflow-hidden rounded-lg border border-white/25 bg-neutral-950/85 px-2.5 text-xs text-white/85 backdrop-blur-sm">
        <div
          data-tauri-drag-region
          title={actionError ?? "Taskbar Strip Edit Mode — open Settings to adjust strip alignment, width, or switch back to Floating"}
          className="flex h-full min-w-0 flex-1 cursor-move items-center gap-1.5 overflow-hidden"
        >
          <GripHorizontal className="pointer-events-none h-3.5 w-3.5 shrink-0 text-sky-400" />
          <span className="pointer-events-none truncate text-[11px] font-medium text-white/85">
            {actionError ? actionError : "Taskbar Strip"}
          </span>
        </div>
        {actionButtons}
      </div>
    );
  }

  return (
    <div className="@container relative flex h-full w-full flex-col overflow-hidden rounded-xl border border-white/25 bg-neutral-950/50 backdrop-blur-sm">
      {/* Top Bar: sibling drag region on left, isolated interactive buttons on right */}
      <header className="flex h-8 shrink-0 items-center justify-between gap-2 border-b border-white/10 px-2.5 text-xs text-white/85">
        <div
          data-tauri-drag-region
          className="flex h-full min-w-0 flex-1 cursor-move items-center gap-1.5 overflow-hidden"
        >
          <GripHorizontal className="pointer-events-none h-3.5 w-3.5 shrink-0 text-sky-400" />
          <span className="pointer-events-none hidden truncate font-medium tracking-wide @[350px]:inline">
            Overlayrical
          </span>
          <span className="pointer-events-none hidden shrink-0 rounded bg-white/10 px-1.5 py-0.5 text-[10px] text-white/70 @[440px]:inline">
            Edit Mode
          </span>
        </div>

        {actionButtons}
      </header>

      {actionError && (
        <div className="shrink-0 truncate border-b border-amber-400/20 bg-amber-500/15 px-3 py-0.5 text-[10px] text-amber-200">
          {actionError}
        </div>
      )}

      {/* Main Content Area */}
      <div className="relative flex min-h-0 flex-1 flex-col items-center justify-center overflow-hidden px-4 py-1.5">
        {children}
      </div>

      {/* Edge & Corner Resize Handles */}
      <div
        onMouseDown={(e) => handleResizeMouseDown(e, "North")}
        className="absolute inset-x-3 top-0 z-30 h-[3px] cursor-n-resize"
      />
      <div
        onMouseDown={(e) => handleResizeMouseDown(e, "South")}
        className="absolute inset-x-3 bottom-0 z-30 h-[3px] cursor-s-resize"
      />
      <div
        onMouseDown={(e) => handleResizeMouseDown(e, "West")}
        className="absolute inset-y-3 left-0 z-30 w-[3px] cursor-w-resize"
      />
      <div
        onMouseDown={(e) => handleResizeMouseDown(e, "East")}
        className="absolute inset-y-3 right-0 z-30 w-[3px] cursor-e-resize"
      />
      <div
        onMouseDown={(e) => handleResizeMouseDown(e, "NorthWest")}
        className="absolute left-0 top-0 z-30 h-2 w-2 cursor-nw-resize"
      />
      <div
        onMouseDown={(e) => handleResizeMouseDown(e, "NorthEast")}
        className="absolute right-0 top-0 z-30 h-2 w-2 cursor-ne-resize"
      />
      <div
        onMouseDown={(e) => handleResizeMouseDown(e, "SouthWest")}
        className="absolute bottom-0 left-0 z-30 h-2 w-2 cursor-sw-resize"
      />
      <div
        onMouseDown={(e) => handleResizeMouseDown(e, "SouthEast")}
        className="absolute bottom-0 right-0 z-30 h-2 w-2 cursor-se-resize"
      />
    </div>
  );
});
