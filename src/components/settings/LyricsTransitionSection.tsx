import { memo } from "react";
import { invoke } from "@tauri-apps/api/core";
import { emitTo } from "@tauri-apps/api/event";
import { Play } from "lucide-react";
import type { UpdateSettingOptions } from "../../hooks/useSettings";
import { EVENT_PREVIEW_TRANSITION } from "../../types/overlay";
import type { ContextLineMode, OverlaySettings, RomanizationMode } from "../../types/settings";
import {
  TRANSITION_PRESETS,
  getTransitionPresetMeta,
  type LyricTransitionStyle,
} from "../../utils/transitions";

const CONTEXT_MODES: Array<{ value: ContextLineMode; label: string }> = [
  { value: "both", label: "Both" },
  { value: "upcoming", label: "Upcoming" },
  { value: "previous", label: "Previous" },
  { value: "current", label: "Current" },
];

const ROMANIZATION_MODES: Array<{ value: RomanizationMode; label: string }> = [
  { value: "off", label: "Off" },
  { value: "subtitle", label: "Subtitle" },
  { value: "replace", label: "Replace" },
];

const LINE_COUNTS = [1, 2, 3, 4];

interface LyricsTransitionSectionProps {
  contextLineMode: ContextLineMode;
  previousLineCount: number;
  upcomingLineCount: number;
  romanizationMode: RomanizationMode;
  transitionStyle: LyricTransitionStyle;
  updateSetting: <K extends keyof OverlaySettings>(
    key: K,
    value: OverlaySettings[K],
    opts?: UpdateSettingOptions,
  ) => void;
}

export const LyricsTransitionSection = memo(function LyricsTransitionSection({
  contextLineMode,
  previousLineCount,
  upcomingLineCount,
  romanizationMode,
  transitionStyle,
  updateSetting,
}: LyricsTransitionSectionProps) {
  const showPrevCount = contextLineMode === "both" || contextLineMode === "previous";
  const showNextCount = contextLineMode === "both" || contextLineMode === "upcoming";

  const setRomanization = (mode: RomanizationMode) => {
    updateSetting("romanizationMode", mode);
    void invoke("set_romanization_enabled", { enabled: mode !== "off" }).catch(() => {});
  };

  return (
    <section className="space-y-2 border-t border-white/10 pt-2.5">
      <span className="block font-medium text-white/80">Lyric Lines &amp; Romanization</span>
      <div className="grid grid-cols-4 gap-1 text-[10px]">
        {CONTEXT_MODES.map((opt) => (
          <button
            key={opt.value}
            type="button"
            onClick={() => updateSetting("contextLineMode", opt.value)}
            className={`rounded border px-1 py-1 font-medium transition-colors ${
              contextLineMode === opt.value
                ? "border-sky-400/50 bg-sky-500/25 text-sky-100"
                : "border-white/15 bg-white/5 text-white/60 hover:text-white"
            }`}
          >
            {opt.label}
          </button>
        ))}
      </div>

      {showPrevCount && (
        <div className="flex items-center justify-between">
          <span className="text-white/65">Previous Lines</span>
          <div className="inline-flex gap-1">
            {LINE_COUNTS.map((n) => (
              <button
                key={`prev-${n}`}
                type="button"
                onClick={() => updateSetting("previousLineCount", n)}
                className={`h-6 w-6 rounded border font-mono text-[10px] transition-colors ${
                  previousLineCount === n
                    ? "border-sky-400/50 bg-sky-500/30 text-sky-100"
                    : "border-white/15 bg-white/5 text-white/60 hover:text-white"
                }`}
              >
                {n}
              </button>
            ))}
          </div>
        </div>
      )}

      {showNextCount && (
        <div className="flex items-center justify-between">
          <span className="text-white/65">Upcoming Lines</span>
          <div className="inline-flex gap-1">
            {LINE_COUNTS.map((n) => (
              <button
                key={`next-${n}`}
                type="button"
                onClick={() => updateSetting("upcomingLineCount", n)}
                className={`h-6 w-6 rounded border font-mono text-[10px] transition-colors ${
                  upcomingLineCount === n
                    ? "border-sky-400/50 bg-sky-500/30 text-sky-100"
                    : "border-white/15 bg-white/5 text-white/60 hover:text-white"
                }`}
              >
                {n}
              </button>
            ))}
          </div>
        </div>
      )}

      <div className="flex items-center justify-between pt-0.5">
        <span
          className="text-white/65"
          title="Offline JP (MeCab/IPADIC) / KR / ZH / Cyrillic romanization"
        >
          Romanization
        </span>
        <div className="inline-flex gap-1 text-[10px]">
          {ROMANIZATION_MODES.map((opt) => (
            <button
              key={opt.value}
              type="button"
              onClick={() => setRomanization(opt.value)}
              className={`cursor-pointer rounded border px-2 py-0.5 transition-colors ${
                romanizationMode === opt.value
                  ? "border-sky-400/50 bg-sky-500/25 text-sky-100"
                  : "border-white/15 bg-white/5 text-white/60 hover:text-white"
              }`}
            >
              {opt.label}
            </button>
          ))}
        </div>
      </div>

      <div className="space-y-1.5 pt-1">
        <div className="flex items-center justify-between">
          <span className="text-white/65">Line Transition</span>
          <button
            type="button"
            onClick={() => void emitTo("main", EVENT_PREVIEW_TRANSITION).catch(() => {})}
            title="Step preview lyrics in Edit Mode to feel the selected easing curve (works when idle or paused)"
            className="inline-flex cursor-pointer items-center gap-1 rounded border border-white/15 bg-white/5 px-1.5 py-0.5 text-[10px] text-white/75 transition-colors hover:bg-white/15 hover:text-white active:scale-[0.97]"
          >
            <Play className="h-2.5 w-2.5" />
            Preview
          </button>
        </div>

        <div className="grid grid-cols-2 gap-1 text-[10px]">
          {TRANSITION_PRESETS.map((preset) => {
            const isSelected = transitionStyle === preset.id;
            return (
              <button
                key={preset.id}
                type="button"
                onClick={() => {
                  const nextStyle: LyricTransitionStyle = preset.id;
                  updateSetting("transitionStyle", nextStyle);
                  window.setTimeout(() => {
                    void emitTo("main", EVENT_PREVIEW_TRANSITION).catch(() => {});
                  }, 25);
                }}
                title={preset.description}
                className={`cursor-pointer rounded border px-2 py-1 text-left font-medium transition-colors active:scale-[0.98] ${
                  isSelected
                    ? "border-sky-400/55 bg-sky-500/25 text-sky-100"
                    : "border-white/15 bg-white/5 text-white/65 hover:bg-white/10 hover:text-white"
                }`}
              >
                {preset.label}
              </button>
            );
          })}
        </div>

        <p className="text-[9px] text-white/50">
          {getTransitionPresetMeta(transitionStyle).description}
        </p>
      </div>
    </section>
  );
});
