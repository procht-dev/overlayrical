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
 * Formats remaining duration as `-m:ss` (clamped at `-0:00`).
 */
export function formatCountdown(positionMs: number, durationMs: number): string {
  const remainingMs = Math.max(0, durationMs - Math.max(0, positionMs));
  return `-${formatElapsed(remainingMs)}`;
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
