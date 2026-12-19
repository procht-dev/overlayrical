import { memo, useMemo, type CSSProperties } from "react";
import type { LyricsPayload, MediaState } from "../types/media";
import type { OverlaySettings } from "../types/settings";
import { resolveFontFamilyCss } from "../utils/fonts";
import { buildOutlineTextShadow } from "../utils/profiles";
import { ALIGN_CLASS, DEMO_PREVIEW_LINES } from "./lyrics/shared";
import { SoftFadeLyrics } from "./lyrics/SoftFadeLyrics";
import { SyncedLyricReel } from "./lyrics/SyncedLyricReel";

interface LyricDisplayProps {
  media: MediaState;
  lyrics: LyricsPayload;
  activeIndex: number;
  settings: OverlaySettings;
  isLocked: boolean;
}

export const LyricDisplay = memo(function LyricDisplay({
  media,
  lyrics,
  activeIndex,
  settings,
  isLocked,
}: LyricDisplayProps) {
  const alignClass = ALIGN_CLASS[settings.alignment];

  const fontFamily = useMemo(() => resolveFontFamilyCss(settings.font), [settings.font]);

  const activeColor =
    settings.theme.albumArtTint && media.track?.accentColor
      ? media.track.accentColor
      : settings.theme.activeColor;
  const contextColor = settings.theme.contextColor;

  const activeShadow = useMemo(
    () =>
      buildOutlineTextShadow(
        settings.theme.outlineColor,
        settings.theme.outlineWidth,
        true,
      ),
    [settings.theme.outlineColor, settings.theme.outlineWidth],
  );

  const contextShadow = useMemo(
    () =>
      buildOutlineTextShadow(
        settings.theme.outlineColor,
        settings.theme.outlineWidth,
        false,
      ),
    [settings.theme.outlineColor, settings.theme.outlineWidth],
  );

  const effectiveFontSize = settings.fontSize;

  const activeStyle = useMemo<CSSProperties>(
    () => ({
      fontSize: `${effectiveFontSize}px`,
      lineHeight: 1.26,
      color: activeColor,
      opacity: settings.opacity,
      textShadow: activeShadow,
    }),
    [effectiveFontSize, activeColor, settings.opacity, activeShadow],
  );

  const plainLines = useMemo(() => {
    if (!lyrics.plainLyrics) return [];
    return lyrics.plainLyrics
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter((l) => l.length > 0);
  }, [lyrics.plainLyrics]);

  const Renderer =
    settings.transitionStyle === "fade" ? SoftFadeLyrics : SyncedLyricReel;

  // Idle / Stopped: render static demo lines in Edit Mode so users can adjust typography & layout.
  if (!media.track || media.status === "stopped") {
    if (isLocked) {
      return null;
    }

    return (
      <Renderer
        trackKey="__edit-preview__"
        lines={DEMO_PREVIEW_LINES}
        activeIndex={1}
        isPaused={false}
        settings={settings}
        effectiveFontSize={effectiveFontSize}
        fontFamily={fontFamily}
        activeColor={activeColor}
        contextColor={contextColor}
        activeShadow={activeShadow}
        contextShadow={contextShadow}
      />
    );
  }

  // Synced LRC lyrics
  if (lyrics.status === "synced" && lyrics.lines.length > 0) {
    return (
      <Renderer
        trackKey={lyrics.trackKey}
        lines={lyrics.lines}
        activeIndex={activeIndex}
        isPaused={media.status === "paused"}
        settings={settings}
        effectiveFontSize={effectiveFontSize}
        fontFamily={fontFamily}
        activeColor={activeColor}
        contextColor={contextColor}
        activeShadow={activeShadow}
        contextShadow={contextShadow}
      />
    );
  }

  // Instrumental track
  if (lyrics.status === "instrumental") {
    if (!settings.showInstrumental) {
      return isLocked ? null : (
        <p className="lyric-shadow-muted px-3 text-xs text-white/55" style={{ fontFamily }}>
          ♪ Instrumental (hidden when locked)
        </p>
      );
    }
    return (
      <div
        className={`flex w-full flex-col justify-center px-3 ${alignClass}`}
        style={{ fontFamily }}
      >
        <p className="font-semibold transition-colors duration-300 ease-in-out" style={activeStyle}>
          ♪ Instrumental
        </p>
      </div>
    );
  }

  // Unsynced plain lyrics fallback
  if (lyrics.status === "plain" && plainLines.length > 0) {
    if (settings.plainLyricsMode === "hide") {
      return isLocked ? null : (
        <p className="lyric-shadow-muted px-3 text-xs text-white/55" style={{ fontFamily }}>
          Unsynced lyrics hidden (enable in Settings)
        </p>
      );
    }

    return (
      <div
        className={`lyric-scrollbar flex min-h-0 w-full shrink flex-col gap-1 overflow-y-auto px-3 py-1 ${alignClass}`}
        style={{ opacity: settings.opacity, fontFamily }}
      >
        {plainLines.map((line, idx) => (
          <p
            key={idx}
            className="font-semibold"
            style={{
              fontSize: `${Math.max(14, Math.round(effectiveFontSize * 0.78))}px`,
              lineHeight: 1.4,
              color: activeColor,
              textShadow: activeShadow,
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
    <div
      className={`flex w-full flex-col justify-center gap-0.5 px-3 ${alignClass}`}
      style={{ fontFamily }}
    >
      <p className="w-full truncate font-semibold" style={activeStyle}>
        {media.track.title}
      </p>
      <p className="lyric-shadow-muted text-xs text-white/70">{fallbackMsg}</p>
    </div>
  );
});
