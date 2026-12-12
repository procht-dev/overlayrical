import { memo } from "react";
import type { UpdateSettingOptions } from "../../hooks/useSettings";
import type { OverlaySettings, TrackInfoSettings } from "../../types/settings";

interface TrackInfoSectionProps {
  trackInfo: TrackInfoSettings;
  updateSetting: <K extends keyof OverlaySettings>(
    key: K,
    value: OverlaySettings[K],
    opts?: UpdateSettingOptions,
  ) => void;
}

export const TrackInfoSection = memo(function TrackInfoSection({
  trackInfo: ti,
  updateSetting,
}: TrackInfoSectionProps) {
  const anyInfoOn = ti.showTitle || ti.showArtist || ti.showAlbum;
  const allInfoOn = ti.showTitle && ti.showArtist && ti.showAlbum;

  const updateTrackInfo = (patch: Partial<TrackInfoSettings>) => {
    updateSetting("trackInfo", { ...ti, ...patch });
  };

  return (
    <section className="space-y-2 border-t border-white/10 pt-2.5">
      <div className="flex items-center justify-between">
        <span className="font-medium text-white/80">Track Info</span>
        <div className="inline-flex gap-1 text-[10px]">
          <button
            type="button"
            onClick={() =>
              updateTrackInfo({
                showTitle: true,
                showArtist: true,
                showAlbum: true,
              })
            }
            className={`rounded px-1.5 py-0.5 transition-colors ${
              allInfoOn
                ? "bg-sky-500/30 text-sky-100"
                : "bg-white/10 text-white/65 hover:text-white"
            }`}
          >
            All
          </button>
          <button
            type="button"
            onClick={() =>
              updateTrackInfo({
                showTitle: false,
                showArtist: false,
                showAlbum: false,
              })
            }
            className={`rounded px-1.5 py-0.5 transition-colors ${
              !anyInfoOn
                ? "bg-sky-500/30 text-sky-100"
                : "bg-white/10 text-white/65 hover:text-white"
            }`}
          >
            Off
          </button>
        </div>
      </div>

      <div className="grid grid-cols-3 gap-1 text-[10px]">
        <button
          type="button"
          onClick={() => updateTrackInfo({ showTitle: !ti.showTitle })}
          className={`rounded border px-1.5 py-1 transition-colors ${
            ti.showTitle
              ? "border-sky-400/50 bg-sky-500/25 text-sky-100"
              : "border-white/15 bg-white/5 text-white/60 hover:text-white"
          }`}
        >
          Title
        </button>
        <button
          type="button"
          onClick={() => updateTrackInfo({ showArtist: !ti.showArtist })}
          className={`rounded border px-1.5 py-1 transition-colors ${
            ti.showArtist
              ? "border-sky-400/50 bg-sky-500/25 text-sky-100"
              : "border-white/15 bg-white/5 text-white/60 hover:text-white"
          }`}
        >
          Artist
        </button>
        <button
          type="button"
          onClick={() => updateTrackInfo({ showAlbum: !ti.showAlbum })}
          className={`rounded border px-1.5 py-1 transition-colors ${
            ti.showAlbum
              ? "border-sky-400/50 bg-sky-500/25 text-sky-100"
              : "border-white/15 bg-white/5 text-white/60 hover:text-white"
          }`}
        >
          Album
        </button>
      </div>

      {anyInfoOn && (
        <div className="flex items-center justify-between text-[10px]">
          <span className="text-white/65">Info Placement</span>
          <div className="inline-flex rounded border border-white/15 bg-white/5 p-0.5">
            {(["top", "bottom"] as const).map((pos) => (
              <button
                key={pos}
                type="button"
                onClick={() => updateTrackInfo({ position: pos })}
                className={`rounded px-2.5 py-0.5 capitalize transition-colors ${
                  ti.position === pos
                    ? "bg-sky-500/35 text-sky-100"
                    : "text-white/60 hover:text-white"
                }`}
              >
                {pos}
              </button>
            ))}
          </div>
        </div>
      )}
    </section>
  );
});
