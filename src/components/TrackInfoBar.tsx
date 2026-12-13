import { memo, useMemo } from "react";
import type { MediaState } from "../types/media";
import type { TextAlignment, ThemeSettings, TrackInfoSettings } from "../types/settings";
import { resolveFontFamilyCss, type FontSelection } from "../utils/fonts";
import { buildOutlineTextShadow } from "../utils/profiles";

interface TrackInfoBarProps {
  media: MediaState;
  config: TrackInfoSettings;
  alignment: TextAlignment;
  font: FontSelection;
  fontSize: number;
  theme: ThemeSettings;
  opacity: number;
  accentColor: string;
  isLocked: boolean;
}

const ALIGN_CLASS: Record<TextAlignment, string> = {
  left: "items-start text-left",
  center: "items-center text-center",
  right: "items-end text-right",
};

interface ResolvedTrackInfo {
  titleText: string | null;
  secondaryText: string | null;
}

function resolveTrackInfoContent(
  media: MediaState,
  config: TrackInfoSettings,
  isLocked: boolean,
): ResolvedTrackInfo | null {
  const anyEnabled = config.showTitle || config.showArtist || config.showAlbum;
  if (!anyEnabled) {
    return null;
  }

  const hasActiveTrack = Boolean(media.track && media.status !== "stopped");
  if (!hasActiveTrack && isLocked) {
    return null;
  }

  const title = hasActiveTrack ? media.track?.title?.trim() ?? "" : "Song Title";
  const artist = hasActiveTrack ? media.track?.artist?.trim() ?? "" : "Artist Name";
  const album = hasActiveTrack ? media.track?.album?.trim() ?? "" : "Album Name";

  const titleText = config.showTitle && title.length > 0 ? title : null;
  const secondaryParts: string[] = [];
  if (config.showArtist && artist.length > 0) {
    secondaryParts.push(artist);
  }
  if (config.showAlbum && album.length > 0) {
    secondaryParts.push(album);
  }
  const secondaryText = secondaryParts.length > 0 ? secondaryParts.join(" • ") : null;

  if (!titleText && !secondaryText) {
    return null;
  }

  return { titleText, secondaryText };
}

/**
 * Pure visibility predicate shared with `App.tsx` so Top/Bottom accessory zones
 * only allocate spacing when TrackInfoBar actually renders content.
 */
export function hasVisibleTrackInfo(
  media: MediaState,
  config: TrackInfoSettings,
  isLocked: boolean,
): boolean {
  return resolveTrackInfoContent(media, config, isLocked) !== null;
}

export const TrackInfoBar = memo(function TrackInfoBar({
  media,
  config,
  alignment,
  font,
  fontSize,
  theme,
  opacity,
  accentColor,
  isLocked,
}: TrackInfoBarProps) {
  const fontFamily = useMemo(() => resolveFontFamilyCss(font), [font]);
  const textShadow = useMemo(
    () => buildOutlineTextShadow(theme.outlineColor, theme.outlineWidth, false),
    [theme.outlineColor, theme.outlineWidth],
  );

  const resolved = resolveTrackInfoContent(media, config, isLocked);
  if (!resolved) {
    return null;
  }

  const titleSizePx = Math.max(12, Math.round(fontSize * 0.58));
  const metaSizePx = Math.max(10, Math.round(fontSize * 0.46));

  return (
    <div
      className={`flex w-full shrink-0 flex-col gap-0.5 px-3 ${ALIGN_CLASS[alignment]}`}
      style={{
        opacity: Math.max(0.35, opacity * 0.92),
        fontFamily,
      }}
    >
      {resolved.titleText && (
        <p
          className="max-w-full truncate font-bold tracking-tight"
          style={{
            fontSize: `${titleSizePx}px`,
            lineHeight: 1.25,
            color: accentColor,
            textShadow,
          }}
        >
          {resolved.titleText}
        </p>
      )}
      {resolved.secondaryText && (
        <p
          className="max-w-full truncate font-medium tracking-tight"
          style={{
            fontSize: `${metaSizePx}px`,
            lineHeight: 1.25,
            color: theme.contextColor,
            opacity: 0.82,
            textShadow,
          }}
        >
          {resolved.secondaryText}
        </p>
      )}
    </div>
  );
});
