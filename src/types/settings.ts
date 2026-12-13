import { DEFAULT_FONT, type FontSelection } from "../utils/fonts.ts";
import {
  DEFAULT_TRANSITION_STYLE,
  type LyricTransitionStyle,
} from "../utils/transitions.ts";

export type TextAlignment = "left" | "center" | "right";
export type PlainLyricsMode = "show" | "hide";
export type ContextLineMode = "both" | "upcoming" | "previous" | "current";
export type OverlayComponentPosition = "top" | "bottom";
export type ProgressBarPosition = OverlayComponentPosition;
export type RomanizationMode = "off" | "subtitle" | "replace";

export interface WindowBounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface ProgressBarSettings {
  showLine: boolean;
  showTimer: boolean;
  showCountdown: boolean;
  position: ProgressBarPosition;
}

export interface TrackInfoSettings {
  showTitle: boolean;
  showArtist: boolean;
  showAlbum: boolean;
  position: OverlayComponentPosition;
}

export interface ThemeSettings {
  activeColor: string;
  contextColor: string;
  outlineColor: string;
  outlineWidth: number;
  albumArtTint: boolean;
}

export interface BackgroundSettings {
  enabled: boolean;
  color: string;
  opacity: number;
  blur: boolean;
  radius: number;
  padding: number;
}

export interface AppProfileOverride {
  windowBounds?: WindowBounds | null;
  fontSize?: number;
  opacity?: number;
  alignment?: TextAlignment;
  contextLineMode?: ContextLineMode;
}

export interface OverlaySettings {
  font: FontSelection;
  fontSize: number;
  opacity: number;
  alignment: TextAlignment;
  offsetMs: number;
  /** Legacy flag retained for migration from v0.1.0 settings.json */
  showAdjacentLines: boolean;
  contextLineMode: ContextLineMode;
  previousLineCount: number;
  upcomingLineCount: number;
  progressBar: ProgressBarSettings;
  trackInfo: TrackInfoSettings;
  theme: ThemeSettings;
  background: BackgroundSettings;
  romanizationMode: RomanizationMode;
  blacklistedApps: string[];
  appProfiles: Record<string, AppProfileOverride>;
  plainLyricsMode: PlainLyricsMode;
  showInstrumental: boolean;
  hideWhenNotPlaying: boolean;
  autoCheckUpdates: boolean;
  skippedUpdateVersion: string | null;
  /** Legacy boolean retained for migration to `transitionStyle` */
  smoothTransitions: boolean;
  transitionStyle: LyricTransitionStyle;
  shortcut: string;
  windowBounds: WindowBounds | null;
}

export const SETTINGS_STORE_FILE = "settings.json";
export const EVENT_SETTINGS_UPDATED = "settings://updated";

export const DEFAULT_PROGRESS_BAR: ProgressBarSettings = {
  showLine: false,
  showTimer: false,
  showCountdown: false,
  position: "bottom",
};

export const DEFAULT_TRACK_INFO: TrackInfoSettings = {
  showTitle: false,
  showArtist: false,
  showAlbum: false,
  position: "top",
};

export const DEFAULT_THEME: ThemeSettings = {
  activeColor: "#ffffff",
  contextColor: "#ffffff",
  outlineColor: "#000000",
  outlineWidth: 0,
  albumArtTint: false,
};

export const DEFAULT_BACKGROUND: BackgroundSettings = {
  enabled: false,
  color: "#0a0a0a",
  opacity: 0.45,
  blur: true,
  radius: 12,
  padding: 12,
};

export const DEFAULT_SETTINGS: OverlaySettings = {
  font: DEFAULT_FONT,
  fontSize: 24,
  opacity: 0.95,
  alignment: "center",
  offsetMs: 0,
  showAdjacentLines: true,
  contextLineMode: "both",
  previousLineCount: 1,
  upcomingLineCount: 1,
  progressBar: DEFAULT_PROGRESS_BAR,
  trackInfo: DEFAULT_TRACK_INFO,
  theme: DEFAULT_THEME,
  background: DEFAULT_BACKGROUND,
  romanizationMode: "off",
  blacklistedApps: [],
  appProfiles: {},
  plainLyricsMode: "show",
  showInstrumental: true,
  hideWhenNotPlaying: true,
  autoCheckUpdates: true,
  skippedUpdateVersion: null,
  smoothTransitions: true,
  transitionStyle: DEFAULT_TRANSITION_STYLE,
  shortcut: "CommandOrControl+Shift+L",
  windowBounds: null,
};
