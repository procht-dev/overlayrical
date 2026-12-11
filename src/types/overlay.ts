export interface OverlayStatus {
  isLocked: boolean;
  isVisible: boolean;
  shortcut: string;
  shortcutRegistered: boolean;
  shortcutError: string | null;
}

export type SettingsTab = "settings" | "apps" | "lyrics";

export const EVENT_MODE_CHANGED = "overlay://mode-changed";
export const EVENT_SETTINGS_TAB = "settings://select-tab";
export const EVENT_SETTINGS_VISIBILITY = "settings://visibility";
export const EVENT_PREVIEW_TRANSITION = "overlay://preview-transition";
