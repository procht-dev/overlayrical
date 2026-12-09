export interface OverlayStatus {
  isLocked: boolean;
  isVisible: boolean;
  shortcut: string;
  shortcutRegistered: boolean;
  shortcutError: string | null;
}

export const EVENT_MODE_CHANGED = "overlay://mode-changed";
export const EVENT_OPEN_SETTINGS = "overlay://open-settings";
