import { memo } from "react";
import type { UpdateSettingOptions } from "../../hooks/useSettings";
import type { OverlaySettings, ProgressBarSettings } from "../../types/settings";

interface ProgressSectionProps {
  progressBar: ProgressBarSettings;
  updateSetting: <K extends keyof OverlaySettings>(
    key: K,
    value: OverlaySettings[K],
    opts?: UpdateSettingOptions,
  ) => void;
}

export const ProgressSection = memo(function ProgressSection({
  progressBar: pb,
  updateSetting,
}: ProgressSectionProps) {
  const anyProgressOn = pb.showLine || pb.showTimer || pb.showCountdown;
  const allProgressOn = pb.showLine && pb.showTimer && pb.showCountdown;

  const updateProgressBar = (patch: Partial<ProgressBarSettings>) => {
    updateSetting("progressBar", { ...pb, ...patch });
  };

  return (
    <section className="space-y-2 border-t border-white/10 pt-2.5">
      <div className="flex items-center justify-between">
        <span className="font-medium text-white/80">Progress Bar</span>
        <div className="inline-flex gap-1 text-[10px]">
          <button
            type="button"
            onClick={() =>
              updateProgressBar({
                showLine: true,
                showTimer: true,
                showCountdown: true,
              })
            }
            className={`rounded px-1.5 py-0.5 transition-colors ${
              allProgressOn
                ? "bg-sky-500/30 text-sky-100"
                : "bg-white/10 text-white/65 hover:text-white"
            }`}
          >
            All
          </button>
          <button
            type="button"
            onClick={() =>
              updateProgressBar({
                showLine: false,
                showTimer: false,
                showCountdown: false,
              })
            }
            className={`rounded px-1.5 py-0.5 transition-colors ${
              !anyProgressOn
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
          onClick={() => updateProgressBar({ showLine: !pb.showLine })}
          className={`rounded border px-1.5 py-1 transition-colors ${
            pb.showLine
              ? "border-sky-400/50 bg-sky-500/25 text-sky-100"
              : "border-white/15 bg-white/5 text-white/60 hover:text-white"
          }`}
        >
          Line
        </button>
        <button
          type="button"
          onClick={() => updateProgressBar({ showTimer: !pb.showTimer })}
          className={`rounded border px-1.5 py-1 transition-colors ${
            pb.showTimer
              ? "border-sky-400/50 bg-sky-500/25 text-sky-100"
              : "border-white/15 bg-white/5 text-white/60 hover:text-white"
          }`}
        >
          Timer
        </button>
        <button
          type="button"
          onClick={() => updateProgressBar({ showCountdown: !pb.showCountdown })}
          className={`rounded border px-1.5 py-1 transition-colors ${
            pb.showCountdown
              ? "border-sky-400/50 bg-sky-500/25 text-sky-100"
              : "border-white/15 bg-white/5 text-white/60 hover:text-white"
          }`}
        >
          Countdown
        </button>
      </div>

      {anyProgressOn && (
        <div className="flex items-center justify-between text-[10px]">
          <span className="text-white/65">Bar Placement</span>
          <div className="inline-flex rounded border border-white/15 bg-white/5 p-0.5">
            {(["top", "bottom"] as const).map((pos) => (
              <button
                key={pos}
                type="button"
                onClick={() => updateProgressBar({ position: pos })}
                className={`rounded px-2.5 py-0.5 capitalize transition-colors ${
                  pb.position === pos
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
