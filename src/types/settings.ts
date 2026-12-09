export type TextAlignment = "left" | "center" | "right";
export type PlainLyricsMode = "show" | "hide";

export interface WindowBounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface OverlaySettings {
  fontSize: number;
  opacity: number;
  alignment: TextAlignment;
  offsetMs: number;
  showAdjacentLines: boolean;
  plainLyricsMode: PlainLyricsMode;
  showInstrumental: boolean;
  shortcut: string;
  windowBounds: WindowBounds | null;
}

export const SETTINGS_STORE_FILE = "settings.json";

export const DEFAULT_SETTINGS: OverlaySettings = {
  fontSize: 24,
  opacity: 0.95,
  alignment: "center",
  offsetMs: 0,
  showAdjacentLines: true,
  plainLyricsMode: "show",
  showInstrumental: true,
  shortcut: "CommandOrControl+Shift+L",
  windowBounds: null,
};
