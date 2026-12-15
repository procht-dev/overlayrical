import { memo, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { MediaState } from "../types/media";
import type { ProgressBarSettings, TextAlignment } from "../types/settings";
import { computeEffectivePositionMs } from "../utils/lyricsSync";
import {
  computeProgressRatio,
  formatCountdown,
  formatElapsed,
} from "../utils/timeFormat";

interface ProgressBarProps {
  media: MediaState;
  config: ProgressBarSettings;
  alignment: TextAlignment;
  opacity: number;
  accentColor: string;
  isLocked: boolean;
  /** Pauses timer ticks when overlay is hidden via tray, blacklisted app, or missing lyrics */
  isHidden?: boolean;
}

const PREVIEW_POS_MS = 83_000;
const PREVIEW_DUR_MS = 238_000;

/**
 * Pure visibility predicate shared with `App.tsx` so Top/Bottom accessory zones
 * only allocate spacing when ProgressBar actually renders content.
 */
export function hasVisibleProgressBar(
  media: MediaState,
  config: ProgressBarSettings,
  isLocked: boolean,
): boolean {
  const anyEnabled = config.showLine || config.showTimer || config.showCountdown;
  if (!anyEnabled) return false;
  const hasActiveTrack = Boolean(media.track && media.status !== "stopped");
  if (!hasActiveTrack) {
    return !isLocked;
  }
  return (media.track?.durationMs ?? 0) > 0;
}

export const ProgressBar = memo(function ProgressBar({
  media,
  config,
  alignment,
  opacity,
  accentColor,
  isLocked,
  isHidden = false,
}: ProgressBarProps) {
  const showText = config.showTimer || config.showCountdown;
  const anyEnabled = config.showLine || showText;
  const durationMs = media.track?.durationMs ?? 0;
  const hasActiveTrack = Boolean(media.track && media.status !== "stopped");

  const [posMs, setPosMs] = useState<number>(() =>
    computeEffectivePositionMs(media, Date.now(), 0),
  );
  const fillRef = useRef<HTMLDivElement | null>(null);
  const anchorRef = useRef<{ basePosMs: number; capturedAtPerfMs: number }>({
    basePosMs: 0,
    capturedAtPerfMs: performance.now(),
  });
  const lastSecRef = useRef<number>(-1);

  // Sync the fill bar transform directly on the DOM ref (without owning `transform` in React's
  // inline style object) so unrelated re-renders never reset it and playback runs without a
  // continuous CSS transition loop on the transparent WebView2 compositor.
  useLayoutEffect(() => {
    if (!anyEnabled || isHidden) return;
    const current = computeEffectivePositionMs(media, Date.now(), 0);
    anchorRef.current = {
      basePosMs: current,
      capturedAtPerfMs: performance.now(),
    };
    lastSecRef.current = Math.floor(current / 1000);
    if (config.showLine && fillRef.current) {
      const ratio = hasActiveTrack
        ? computeProgressRatio(current, durationMs)
        : computeProgressRatio(PREVIEW_POS_MS, PREVIEW_DUR_MS);
      fillRef.current.style.transform = `scaleX(${ratio.toFixed(4)})`;
    }
    setPosMs(current);
  }, [media, anyEnabled, isHidden, config.showLine, showText, hasActiveTrack, durationMs]);

  useEffect(() => {
    if (
      !anyEnabled ||
      isHidden ||
      !hasActiveTrack ||
      media.status !== "playing" ||
      durationMs <= 0
    ) {
      return;
    }

    const id = window.setInterval(() => {
      const { basePosMs, capturedAtPerfMs } = anchorRef.current;
      const elapsed = Math.max(0, performance.now() - capturedAtPerfMs);
      const next = Math.min(durationMs, basePosMs + elapsed);

      if (config.showLine && fillRef.current) {
        fillRef.current.style.transform = `scaleX(${computeProgressRatio(next, durationMs).toFixed(4)})`;
      }

      if (showText) {
        const nextSec = Math.floor(next / 1000);
        if (nextSec !== lastSecRef.current) {
          lastSecRef.current = nextSec;
          setPosMs(next);
        }
      }
    }, 500);

    return () => window.clearInterval(id);
  }, [anyEnabled, isHidden, hasActiveTrack, media.status, durationMs, config.showLine, showText]);

  if (!anyEnabled) {
    return null;
  }

  if (!hasActiveTrack) {
    if (isLocked) return null;
  } else if (durationMs <= 0) {
    return null;
  }

  const displayPosMs = hasActiveTrack ? posMs : PREVIEW_POS_MS;
  const displayDurMs = hasActiveTrack ? durationMs : PREVIEW_DUR_MS;

  const alignItems =
    alignment === "left"
      ? "items-start"
      : alignment === "right"
        ? "items-end"
        : "items-center";

  const justifyLabels =
    config.showTimer && config.showCountdown
      ? "justify-between"
      : alignment === "left"
        ? "justify-start"
        : alignment === "right"
          ? "justify-end"
          : "justify-center";

  return (
    <div
      className={`flex w-full shrink-0 flex-col gap-1 px-3 ${alignItems}`}
      style={{ opacity: Math.max(0.3, opacity * 0.88) }}
    >
      <div className="flex w-full max-w-md flex-col gap-1">
        {config.showLine && (
          <div className="h-1 w-full overflow-hidden rounded-full bg-white/20 shadow-[0_1px_4px_rgba(0,0,0,0.85)]">
            <div
              ref={fillRef}
              className="h-full w-full origin-left rounded-full"
              style={{ backgroundColor: accentColor }}
            />
          </div>
        )}

        {(config.showTimer || config.showCountdown) && (
          <div
            className={`lyric-shadow-muted flex w-full items-center gap-3 font-mono text-[11px] font-medium tabular-nums tracking-tight text-white/85 ${justifyLabels}`}
          >
            {config.showTimer && (
              <span>
                {formatElapsed(displayPosMs)} / {formatElapsed(displayDurMs)}
              </span>
            )}
            {config.showCountdown && (
              <span>{formatCountdown(displayPosMs, displayDurMs)}</span>
            )}
          </div>
        )}
      </div>
    </div>
  );
});
