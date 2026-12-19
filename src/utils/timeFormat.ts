/**
 * Formats milliseconds as `m:ss` (or `h:mm:ss` when >= 1 hour).
 */
export function formatElapsed(ms: number): string {
  const totalSecs = Math.max(0, Math.floor(Number.isFinite(ms) ? ms / 1000 : 0));
  const hours = Math.floor(totalSecs / 3600);
  const mins = Math.floor((totalSecs % 3600) / 60);
  const secs = totalSecs % 60;

  if (hours > 0) {
    return `${hours}:${mins.toString().padStart(2, "0")}:${secs.toString().padStart(2, "0")}`;
  }
  return `${mins}:${secs.toString().padStart(2, "0")}`;
}

/**
 * Formats remaining duration as `-m:ss` (clamped at `-0:00`), derived from whole
 * elapsed seconds so `elapsed + countdown` always sums cleanly to `duration`.
 */
export function formatCountdown(positionMs: number, durationMs: number): string {
  const totalSecs = Math.max(0, Math.floor(Number.isFinite(durationMs) ? durationMs / 1000 : 0));
  const elapsedSecs = Math.max(
    0,
    Math.min(totalSecs, Math.floor(Number.isFinite(positionMs) ? positionMs / 1000 : 0)),
  );
  const remainingSecs = Math.max(0, totalSecs - elapsedSecs);
  return `-${formatElapsed(remainingSecs * 1000)}`;
}

/**
 * Computes normalized progress ratio in `[0, 1]`.
 */
export function computeProgressRatio(positionMs: number, durationMs: number): number {
  if (!Number.isFinite(durationMs) || durationMs <= 0) {
    return 0;
  }
  return Math.max(0, Math.min(1, positionMs / durationMs));
}
