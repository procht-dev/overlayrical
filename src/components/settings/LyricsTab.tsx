import { memo } from "react";
import { useMediaStatus } from "../../hooks/useMediaStatus";
import { LyricPickerModal } from "../LyricPickerModal";

export const LyricsTab = memo(function LyricsTab() {
  const { media, lyrics } = useMediaStatus(true);

  return (
    <div className="flex min-h-0 flex-1 flex-col p-3">
      <LyricPickerModal track={media.track} lyrics={lyrics} />
    </div>
  );
});
