import type { LyricLine, MediaState } from "../types/media.ts";

/**
 * Computes the effective playback position (ms) at `nowUnixMs`, applying the
 * user's timing offset and clamping cleanly to `[0, durationMs]`.
 */
export function computeEffectivePositionMs(
  media: MediaState,
  nowUnixMs: number,
  offsetMs: number,
): number {
  const elapsedMs =
    media.status === "playing" && media.anchorTimestampMs > 0
      ? Math.max(0, nowUnixMs - media.anchorTimestampMs)
      : 0;

  let pos = media.positionMs + elapsedMs;
  const durationMs = media.track?.durationMs ?? 0;
  if (durationMs > 0) {
    pos = Math.min(pos, durationMs);
  }

  const adjusted = pos + offsetMs;
  if (durationMs > 0) {
    return Math.max(0, Math.min(adjusted, durationMs));
  }
  return Math.max(0, adjusted);
}

/**
 * Binary-searches sorted `lines` for the active lyric line index at `positionMs`.
 * Returns `-1` when `lines` is empty or `positionMs` precedes the first timestamp.
 */
export function findActiveLineIndex(
  lines: readonly LyricLine[],
  positionMs: number,
): number {
  if (lines.length === 0 || positionMs < lines[0].timeMs) {
    return -1;
  }

  let low = 0;
  let high = lines.length - 1;
  let result = 0;

  while (low <= high) {
    const mid = (low + high) >>> 1;
    if (lines[mid].timeMs <= positionMs) {
      result = mid;
      low = mid + 1;
    } else {
      high = mid - 1;
    }
  }

  return result;
}

/** Maximum backward clock/SMTC jitter (ms) damped on the same playing track to prevent N -> N-1 -> N flicker. */
export const BACKWARD_DRIFT_DAMP_MS = 350;

/**
 * Returns true when an incoming media snapshot on the same actively playing track is
 * only slightly behind our live monotonic clock (< 350ms) and should be damped rather
 * than causing a brief backward line flicker.
 */
export function shouldDampBackwardDrift(
  localPosMs: number,
  incomingPosMs: number,
  sameTrack: boolean,
  isPlaying: boolean,
): boolean {
  if (!sameTrack || !isPlaying) return false;
  const backwardDelta = localPosMs - incomingPosMs;
  return backwardDelta > 0 && backwardDelta < BACKWARD_DRIFT_DAMP_MS;
}

/**
 * Computes the exact milliseconds to wait until the next lyric timestamp,
 * clamped to `[16, 1000]` ms for high precision with minimal JS wakeups.
 * Returns `null` when already on (or past) the final line, or when the next
 * timestamp exceeds `durationMs` (preventing a 16ms end-of-track timer spin).
 */
export function computeNextLineDelayMs(
  lines: readonly LyricLine[],
  activeIndex: number,
  adjustedPosMs: number,
  durationMs = 0,
): number | null {
  const nextIdx = activeIndex + 1;
  if (nextIdx < 0 || nextIdx >= lines.length) {
    return null;
  }
  if (durationMs > 0 && lines[nextIdx].timeMs > durationMs) {
    return null;
  }
  const delta = lines[nextIdx].timeMs - adjustedPosMs + 6;
  return Math.max(16, Math.min(1000, Math.ceil(delta)));
}
