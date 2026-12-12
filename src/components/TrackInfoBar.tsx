import { memo, useMemo } from "react";
import type { MediaState } from "../types/media";
import type { TextAlignment, TrackInfoSettings } from "../types/settings";
import { resolveFontFamilyCss, type FontSelection } from "../utils/fonts";

interface TrackInfoBarProps {
  media: MediaState;
  config: TrackInfoSettings;
  alignment: TextAlignment;
  font: FontSelection;
  opacity: number;
  accentColor: string;
  isLocked: boolean;
}

const ALIGN_CLASS: Record<TextAlignment, string> = {
  left: "items-start text-left",
  center: "items-center text-center",
  right: "items-end text-right",
};

export const TrackInfoBar = memo(function TrackInfoBar({
  media,
  config,
  alignment,
  font,
  opacity,
  accentColor,
  isLocked,
}: TrackInfoBarProps) {
  const anyEnabled = config.showTitle || config.showArtist || config.showAlbum;
  const fontFamily = useMemo(() => resolveFontFamilyCss(font), [font]);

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

  const showTitleText = config.showTitle && title.length > 0;
  const secondaryParts: string[] = [];
  if (config.showArtist && artist.length > 0) {
    secondaryParts.push(artist);
  }
  if (config.showAlbum && album.length > 0) {
    secondaryParts.push(album);
  }
  const secondaryText = secondaryParts.join(" • ");

  if (!showTitleText && secondaryText.length === 0) {
    return null;
  }

  return (
    <div
      className={`flex w-full shrink-0 flex-col gap-0.5 px-3 ${ALIGN_CLASS[alignment]}`}
      style={{
        opacity: Math.max(0.35, opacity * 0.9),
        fontFamily,
      }}
    >
      {showTitleText && (
        <p
          className="lyric-shadow-muted max-w-full truncate text-[13px] font-semibold leading-tight tracking-tight"
          style={{ color: accentColor }}
        >
          {title}
        </p>
      )}
      {secondaryText.length > 0 && (
        <p className="lyric-shadow-muted max-w-full truncate text-[11px] font-medium leading-tight text-white/80">
          {secondaryText}
        </p>
      )}
    </div>
  );
});
