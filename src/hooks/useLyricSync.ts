import { useEffect, useRef, useState } from "react";
import type { LyricsPayload, MediaState } from "../types/media";
import {
  computeEffectivePositionMs,
  computeNextLineDelayMs,
  findActiveLineIndex,
  shouldDampBackwardDrift,
} from "../utils/lyricsSync";

/**
 * Maintains the active synced lyric line index using an exact next-line `setTimeout`
 * scheduler (zero idle ticks, ~10-25x fewer wakeups than 100ms polling, frame-accurate
 * transitions) with monotonic backward-drift damping to eliminate SMTC boundary flicker.
 */
export function useLyricSync(
  media: MediaState,
  lyrics: LyricsPayload,
  offsetMs: number,
  paused = false,
): number {
  const [activeIndex, setActiveIndex] = useState<number>(-1);
  const activeIndexRef = useRef<number>(-1);
  const lastTrackKeyRef = useRef<string>("");
  const lastOffsetRef = useRef<number>(offsetMs);
  const localAnchorRef = useRef<{
    basePosMs: number;
    capturedAtPerfMs: number;
    wasPlaying: boolean;
  }>({
    basePosMs: 0,
    capturedAtPerfMs: performance.now(),
    wasPlaying: false,
  });

  const commitIndex = (nextIndex: number) => {
    if (nextIndex !== activeIndexRef.current) {
      activeIndexRef.current = nextIndex;
      setActiveIndex(nextIndex);
    }
  };

  // Re-anchor monotonically whenever media snapshot, lyrics, offset, or visibility changes.
  useEffect(() => {
    if (paused) return;
    const nowPerf = performance.now();
    const incomingPos = computeEffectivePositionMs(media, Date.now(), 0);
    const sameTrack =
      lyrics.trackKey.length > 0 && lyrics.trackKey === lastTrackKeyRef.current;
    const offsetChanged = offsetMs !== lastOffsetRef.current;

    const prev = localAnchorRef.current;
    const liveLocalPos = prev.wasPlaying
      ? prev.basePosMs + Math.max(0, nowPerf - prev.capturedAtPerfMs)
      : prev.basePosMs;

    const dampDrift =
      !offsetChanged &&
      prev.wasPlaying &&
      shouldDampBackwardDrift(
        liveLocalPos,
        incomingPos,
        sameTrack,
        media.status === "playing",
      );

    const effectiveBasePos = dampDrift ? liveLocalPos : incomingPos;
    localAnchorRef.current = {
      basePosMs: effectiveBasePos,
      capturedAtPerfMs: nowPerf,
      wasPlaying: media.status === "playing",
    };
    lastTrackKeyRef.current = lyrics.trackKey;
    lastOffsetRef.current = offsetMs;

    if (lyrics.status !== "synced" || lyrics.lines.length === 0) {
      commitIndex(-1);
      return;
    }

    const durationMs = media.track?.durationMs ?? 0;
    const adjusted = Math.max(
      0,
      durationMs > 0
        ? Math.min(effectiveBasePos + offsetMs, durationMs)
        : effectiveBasePos + offsetMs,
    );
    commitIndex(findActiveLineIndex(lyrics.lines, adjusted));
  }, [media, lyrics, offsetMs, paused]);

  // Schedule a single exact next-line timeout strictly while actively playing & visible.
  useEffect(() => {
    if (
      paused ||
      media.status !== "playing" ||
      lyrics.status !== "synced" ||
      lyrics.lines.length === 0
    ) {
      return;
    }

    let timerId: number | null = null;
    let cancelled = false;
    const durationMs = media.track?.durationMs ?? 0;

    const scheduleNext = () => {
      if (cancelled) return;
      const { basePosMs, capturedAtPerfMs } = localAnchorRef.current;
      const elapsed = Math.max(0, performance.now() - capturedAtPerfMs);
      const rawPos = basePosMs + elapsed + offsetMs;
      const clampedPos =
        durationMs > 0
          ? Math.max(0, Math.min(rawPos, durationMs))
          : Math.max(0, rawPos);

      const idx = findActiveLineIndex(lyrics.lines, clampedPos);
      commitIndex(idx);

      const delayMs = computeNextLineDelayMs(lyrics.lines, idx, clampedPos, durationMs);
      if (delayMs !== null) {
        timerId = window.setTimeout(scheduleNext, delayMs);
      }
    };

    scheduleNext();

    return () => {
      cancelled = true;
      if (timerId !== null) {
        window.clearTimeout(timerId);
      }
    };
  }, [
    paused,
    media.status,
    media.positionMs,
    media.anchorTimestampMs,
    media.track?.durationMs,
    lyrics,
    offsetMs,
  ]);

  return activeIndex;
}
