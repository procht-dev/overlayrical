import type { LyricLine } from "../../types/media";
import type { OverlaySettings, TextAlignment } from "../../types/settings";

export const ALIGN_CLASS: Record<TextAlignment, string> = {
  left: "items-start text-left",
  center: "items-center text-center",
  right: "items-end text-right",
};

export const TRANSFORM_ORIGIN: Record<TextAlignment, string> = {
  left: "left center",
  center: "center center",
  right: "right center",
};

export const DISTANCE_OPACITY = [0.56, 0.38, 0.25, 0.17];

export const DEMO_PREVIEW_LINES: readonly LyricLine[] = [
  { timeMs: 0, text: "First lyric line in Edit Mode preview" },
  { timeMs: 3000, text: "Smooth GPU-composited lyric glide" },
  { timeMs: 6000, text: "Every single transition stays sharp and steady" },
  {
    timeMs: 9000,
    text: "Zero layout twitching even when longer lines wrap cleanly across the bar",
  },
  { timeMs: 12000, text: "Switch between seven easing styles anytime" },
  { timeMs: 15000, text: "From silky springs down to instant beat switches" },
];

export interface SyncedRendererProps {
  trackKey: string;
  lines: readonly LyricLine[];
  activeIndex: number;
  isPaused: boolean;
  settings: OverlaySettings;
  isTaskbarStrip: boolean;
  effectiveFontSize: number;
  fontFamily: string;
  activeColor: string;
  contextColor: string;
  activeShadow: string;
  contextShadow: string;
}

export function formatLineText(text: string): string {
  const trimmed = text.trim();
  return trimmed.length > 0 ? trimmed : "♪";
}

export function displayTextForLine(
  line: LyricLine,
  mode: OverlaySettings["romanizationMode"],
): string {
  if (mode === "replace" && line.romanized && line.romanized.trim().length > 0) {
    return line.romanized.trim();
  }
  return formatLineText(line.text);
}
