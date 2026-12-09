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
