import { memo, type MouseEvent, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  AlertTriangle,
  ArrowUpCircle,
  EyeOff,
  GripHorizontal,
  ListMusic,
  Lock,
  Settings,
} from "lucide-react";
import type { OverlayStatus, SettingsTab } from "../types/overlay";

interface EditChromeProps {
  status: OverlayStatus;
  isLocked: boolean;
  actionError?: string | null;
  availableUpdateVersion?: string | null;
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
  isLocked,
  actionError = null,
  availableUpdateVersion = null,
  onOpenPanel,
  onLock,
  onHide,
  children,
}: EditChromeProps) {
  const actionButtons = isLocked ? null : (
    <div
      className="relative z-20 flex shrink-0 items-center gap-1"
      onMouseDown={(e) => e.stopPropagation()}
    >
      {availableUpdateVersion && (
        <button
          type="button"
          onClick={() => onOpenPanel("settings")}
          title={`Overlayrical v${availableUpdateVersion} is available — click to review release notes or update`}
          className="mr-0.5 inline-flex cursor-pointer items-center gap-1 rounded border border-emerald-400/40 bg-emerald-500/20 px-1.5 py-0.5 text-[10px] font-medium text-emerald-200 transition-colors hover:bg-emerald-500/35 hover:text-white"
        >
          <ArrowUpCircle className="h-3 w-3 shrink-0" />
          <span className="hidden @[380px]:inline">v{availableUpdateVersion}</span>
        </button>
      )}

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

  // Keep the exact same DOM shell and content-box insets (33px header + 1px border + px-3 py-1.5)
  // across Locked and Edit Mode so toggling lock never remounts `{children}`, shifts coordinates,
  // or triggers line re-wrapping.
  return (
    <div
      className={
        isLocked
          ? "pointer-events-none relative flex h-full w-full flex-col overflow-hidden rounded-xl border border-transparent bg-transparent"
          : "@container relative flex h-full w-full flex-col overflow-hidden rounded-xl border border-white/25 bg-neutral-950/50 backdrop-blur-sm"
      }
    >
      {/* Top Bar: invisible 33px spacer while Locked (click-through via OS), interactive drag bar in Edit Mode */}
      {isLocked ? (
        <div aria-hidden="true" className="h-8 shrink-0 border-b border-transparent" />
      ) : (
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
      )}

      {!isLocked && actionError && (
        <div className="shrink-0 truncate border-b border-amber-400/20 bg-amber-500/15 px-3 py-0.5 text-[10px] text-amber-200">
          {actionError}
        </div>
      )}

      {/* Main Content Area: flex-1 min-h-0 ensures inner max-h-full never clips top lyrics under the header */}
      <div className="relative flex min-h-0 flex-1 flex-col items-center justify-center overflow-hidden px-3 py-1.5">
        {children}
      </div>

      {/* Edge & Corner Resize Handles (Edit Mode only) */}
      {!isLocked && (
        <>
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
        </>
      )}
    </div>
  );
});
