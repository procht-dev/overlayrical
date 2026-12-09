import { useMemo, type CSSProperties } from "react";
import type { LyricsPayload, MediaState } from "../types/media";
import type { OverlaySettings, TextAlignment } from "../types/settings";

interface LyricDisplayProps {
  media: MediaState;
  lyrics: LyricsPayload;
  activeIndex: number;
  settings: OverlaySettings;
  isLocked: boolean;
}

const ALIGN_CLASS: Record<TextAlignment, string> = {
  left: "items-start text-left",
  center: "items-center text-center",
  right: "items-end text-right",
};

function formatLineText(text: string): string {
  const trimmed = text.trim();
  return trimmed.length > 0 ? trimmed : "♪";
}

export function LyricDisplay({
  media,
  lyrics,
  activeIndex,
  settings,
  isLocked,
}: LyricDisplayProps) {
  const alignClass = ALIGN_CLASS[settings.alignment];
  const activeStyle: CSSProperties = {
    fontSize: `${settings.fontSize}px`,
    lineHeight: 1.28,
    opacity: settings.opacity,
  };
  const adjacentSizePx = Math.max(12, Math.round(settings.fontSize * 0.62));
  const adjacentStyle: CSSProperties = {
    fontSize: `${adjacentSizePx}px`,
    lineHeight: 1.35,
    opacity: Math.max(0.2, settings.opacity * 0.52),
  };

  const plainLines = useMemo(() => {
    if (!lyrics.plainLyrics) return [];
    return lyrics.plainLyrics
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter((l) => l.length > 0);
  }, [lyrics.plainLyrics]);

  // When locked and no track is active (Stopped), keep the screen completely clear.
  if (!media.track || media.status === "stopped") {
    if (isLocked) {
      return null;
    }
    return (
      <div className={`flex w-full flex-col justify-center gap-1.5 px-3 ${alignClass}`}>
        {settings.showAdjacentLines && (
          <p className="lyric-shadow-muted font-medium text-white" style={adjacentStyle}>
            Previous lyric line preview
          </p>
        )}
        <p className="lyric-shadow-active font-bold tracking-tight text-white" style={activeStyle}>
          Active lyric line preview
        </p>
        {settings.showAdjacentLines && (
          <p className="lyric-shadow-muted font-medium text-white" style={adjacentStyle}>
            Next lyric line preview
          </p>
        )}
      </div>
    );
  }

  // Synced LRC lyrics
  if (lyrics.status === "synced" && lyrics.lines.length > 0) {
    const prevLine = activeIndex > 0 ? lyrics.lines[activeIndex - 1] : null;
    const currentLine = activeIndex >= 0 ? lyrics.lines[activeIndex] : null;
    const nextLine =
      activeIndex + 1 < lyrics.lines.length ? lyrics.lines[activeIndex + 1] : null;

    const activeDisplay = currentLine ? formatLineText(currentLine.text) : "♪";
    const isPaused = media.status === "paused";

    return (
      <div
        className={`flex w-full flex-col justify-center gap-1.5 px-3 transition-opacity duration-300 ${alignClass} ${
          isPaused ? "opacity-75" : "opacity-100"
        }`}
      >
        {settings.showAdjacentLines && (
          <p
            className="lyric-shadow-muted min-h-[1.2em] font-medium text-white transition-all duration-200"
            style={adjacentStyle}
          >
            {prevLine ? formatLineText(prevLine.text) : "\u00A0"}
          </p>
        )}

        <p
          key={activeIndex}
          className="lyric-shadow-active animate-lyric-enter font-bold tracking-tight text-white"
          style={activeStyle}
        >
          {activeDisplay}
        </p>

        {settings.showAdjacentLines && (
          <p
            className="lyric-shadow-muted min-h-[1.2em] font-medium text-white transition-all duration-200"
            style={adjacentStyle}
          >
            {nextLine ? formatLineText(nextLine.text) : "\u00A0"}
          </p>
        )}
      </div>
    );
  }

  // Instrumental track
  if (lyrics.status === "instrumental") {
    if (!settings.showInstrumental) {
      return isLocked ? null : (
        <p className="lyric-shadow-muted text-xs text-white/55">
          ♪ Instrumental (hidden when locked)
        </p>
      );
    }
    return (
      <div className={`flex w-full flex-col justify-center px-3 ${alignClass}`}>
        <p className="lyric-shadow-active font-semibold text-white" style={activeStyle}>
          ♪ Instrumental
        </p>
      </div>
    );
  }

  // Unsynced plain lyrics fallback
  if (lyrics.status === "plain" && plainLines.length > 0) {
    if (settings.plainLyricsMode === "hide") {
      return isLocked ? null : (
        <p className="lyric-shadow-muted text-xs text-white/55">
          Unsynced lyrics hidden (enable in Settings)
        </p>
      );
    }

    return (
      <div
        className={`lyric-scrollbar flex h-full max-h-full w-full flex-col gap-1 overflow-y-auto px-3 py-1 ${alignClass}`}
        style={{ opacity: settings.opacity }}
      >
        {plainLines.map((line, idx) => (
          <p
            key={idx}
            className="lyric-shadow-active font-semibold text-white"
            style={{
              fontSize: `${Math.max(14, Math.round(settings.fontSize * 0.78))}px`,
              lineHeight: 1.4,
            }}
          >
            {line}
          </p>
        ))}
      </div>
    );
  }

  // Loading / NotFound / Error
  if (isLocked) {
    return null;
  }

  const fallbackMsg =
    lyrics.status === "loading"
      ? "Fetching lyrics from LRCLIB..."
      : lyrics.status === "error"
        ? `Lyrics error: ${lyrics.error ?? "Request failed"}`
        : "No lyrics found on LRCLIB for this track";

  return (
    <div className={`flex w-full flex-col justify-center gap-1 px-3 ${alignClass}`}>
      <p className="lyric-shadow-active truncate font-semibold text-white" style={activeStyle}>
        {media.track.title}
      </p>
      <p className="lyric-shadow-muted text-xs text-white/70">{fallbackMsg}</p>
    </div>
  );
}
