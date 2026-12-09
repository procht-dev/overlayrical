import { useEffect, useRef, useState } from "react";
import type { LyricsPayload, MediaState } from "../types/media";
import {
  computeEffectivePositionMs,
  findActiveLineIndex,
} from "../utils/lyricsSync";

const INTERPOLATION_INTERVAL_MS = 100;

/**
 * Maintains the active synced lyric line index using lightweight 100ms local
 * timestamp interpolation only while playback is active (`media.status === "playing"`).
 * Re-renders the consumer strictly when the active line index changes.
 */
export function useLyricSync(
  media: MediaState,
  lyrics: LyricsPayload,
  offsetMs: number,
): number {
  const [activeIndex, setActiveIndex] = useState<number>(-1);
  const activeIndexRef = useRef<number>(-1);
  const localAnchorRef = useRef<{
    basePosMs: number;
    capturedAtPerfMs: number;
  }>({
    basePosMs: 0,
    capturedAtPerfMs: performance.now(),
  });

  const commitIndex = (nextIndex: number) => {
    if (nextIndex !== activeIndexRef.current) {
      activeIndexRef.current = nextIndex;
      setActiveIndex(nextIndex);
    }
  };

  // Re-anchor monotonically whenever media snapshot, lyrics, or offset changes.
  useEffect(() => {
    const initialPos = computeEffectivePositionMs(media, Date.now(), 0);
    localAnchorRef.current = {
      basePosMs: initialPos,
      capturedAtPerfMs: performance.now(),
    };

    if (lyrics.status !== "synced" || lyrics.lines.length === 0) {
      commitIndex(-1);
      return;
    }

    const durationMs = media.track?.durationMs ?? 0;
    const adjusted = Math.max(
      0,
      durationMs > 0
        ? Math.min(initialPos + offsetMs, durationMs)
        : initialPos + offsetMs,
    );
    commitIndex(findActiveLineIndex(lyrics.lines, adjusted));
  }, [media, lyrics, offsetMs]);

  // Run 100ms local timer strictly when actively playing synced lyrics.
  useEffect(() => {
    if (
      media.status !== "playing" ||
      lyrics.status !== "synced" ||
      lyrics.lines.length === 0
    ) {
      return;
    }

    const durationMs = media.track?.durationMs ?? 0;
    const tick = () => {
      const { basePosMs, capturedAtPerfMs } = localAnchorRef.current;
      const elapsed = Math.max(0, performance.now() - capturedAtPerfMs);
      const rawPos = basePosMs + elapsed + offsetMs;
      const clampedPos =
        durationMs > 0
          ? Math.max(0, Math.min(rawPos, durationMs))
          : Math.max(0, rawPos);
      commitIndex(findActiveLineIndex(lyrics.lines, clampedPos));
    };

    const id = window.setInterval(tick, INTERPOLATION_INTERVAL_MS);
    return () => window.clearInterval(id);
  }, [media.status, media.track?.durationMs, lyrics, offsetMs]);

  return activeIndex;
}
