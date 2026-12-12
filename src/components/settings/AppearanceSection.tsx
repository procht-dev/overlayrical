import { memo } from "react";
import { Palette } from "lucide-react";
import type { UpdateSettingOptions } from "../../hooks/useSettings";
import type { BackgroundSettings, OverlaySettings, ThemeSettings } from "../../types/settings";

const SLIDER_THROTTLE: UpdateSettingOptions = { throttlePersistMs: 150 };

interface AppearanceSectionProps {
  theme: ThemeSettings;
  background: BackgroundSettings;
  trackAccentColor?: string | null;
  updateSetting: <K extends keyof OverlaySettings>(
    key: K,
    value: OverlaySettings[K],
    opts?: UpdateSettingOptions,
  ) => void;
}

export const AppearanceSection = memo(function AppearanceSection({
  theme,
  background,
  trackAccentColor,
  updateSetting,
}: AppearanceSectionProps) {
  const updateTheme = (patch: Partial<ThemeSettings>, opts?: UpdateSettingOptions) => {
    updateSetting("theme", { ...theme, ...patch }, opts);
  };

  const updateBackground = (patch: Partial<BackgroundSettings>, opts?: UpdateSettingOptions) => {
    updateSetting("background", { ...background, ...patch }, opts);
  };

  return (
    <>
      {/* Colors, Outline & Album Art Tinting */}
      <section className="space-y-2 border-t border-white/10 pt-2.5">
        <div className="flex items-center justify-between">
          <span className="inline-flex items-center gap-1 font-medium text-white/80">
            <Palette className="h-3 w-3 text-sky-400" />
            Colors &amp; Outline
          </span>
          <button
            type="button"
            onClick={() => updateTheme({ albumArtTint: !theme.albumArtTint })}
            className={`inline-flex items-center gap-1.5 rounded border px-2 py-0.5 text-[10px] transition-colors ${
              theme.albumArtTint
                ? "border-sky-400/50 bg-sky-500/25 text-sky-100"
                : "border-white/15 bg-white/5 text-white/60 hover:text-white"
            }`}
          >
            {trackAccentColor && (
              <span
                className="h-2.5 w-2.5 rounded-full border border-white/40"
                style={{ backgroundColor: trackAccentColor }}
              />
            )}
            Album Tint: {theme.albumArtTint ? "On" : "Off"}
          </button>
        </div>

        <div className="grid grid-cols-3 gap-1.5 text-[10px]">
          <label className="flex items-center justify-between rounded border border-white/15 bg-white/5 px-2 py-1">
            <span className="text-white/65">Active</span>
            <input
              type="color"
              value={theme.activeColor}
              onChange={(e) => updateTheme({ activeColor: e.target.value }, SLIDER_THROTTLE)}
              className="h-4 w-5 cursor-pointer bg-transparent"
            />
          </label>
          <label className="flex items-center justify-between rounded border border-white/15 bg-white/5 px-2 py-1">
            <span className="text-white/65">Other</span>
            <input
              type="color"
              value={theme.contextColor}
              onChange={(e) => updateTheme({ contextColor: e.target.value }, SLIDER_THROTTLE)}
              className="h-4 w-5 cursor-pointer bg-transparent"
            />
          </label>
          <label className="flex items-center justify-between rounded border border-white/15 bg-white/5 px-2 py-1">
            <span className="text-white/65">Outline</span>
            <input
              type="color"
              value={theme.outlineColor}
              onChange={(e) => updateTheme({ outlineColor: e.target.value }, SLIDER_THROTTLE)}
              className="h-4 w-5 cursor-pointer bg-transparent"
            />
          </label>
        </div>

        <div>
          <div className="mb-1 flex items-center justify-between">
            <span className="text-white/65">Outline Stroke Width</span>
            <span className="font-mono text-[10px] text-sky-300">
              {theme.outlineWidth === 0 ? "Shadow Only" : `${theme.outlineWidth}px`}
            </span>
          </div>
          <input
            type="range"
            min={0}
            max={3}
            step={0.5}
            value={theme.outlineWidth}
            onChange={(e) =>
              updateTheme({ outlineWidth: Number(e.target.value) }, SLIDER_THROTTLE)
            }
            className="h-1.5 w-full cursor-pointer accent-sky-400"
          />
        </div>
      </section>

      {/* Toggleable Translucent Background */}
      <section className="space-y-2 border-t border-white/10 pt-2.5">
        <div className="flex items-center justify-between">
          <span className="font-medium text-white/80">Transparent Background</span>
          <button
            type="button"
            onClick={() => updateBackground({ enabled: !background.enabled })}
            className={`rounded border px-2 py-0.5 text-[10px] transition-colors ${
              background.enabled
                ? "border-sky-400/50 bg-sky-500/25 text-sky-100"
                : "border-white/15 bg-white/5 text-white/60 hover:text-white"
            }`}
          >
            {background.enabled ? "Backing On" : "Fully Clear"}
          </button>
        </div>

        {background.enabled && (
          <div className="space-y-2 rounded border border-white/10 bg-black/25 p-2 text-[10px]">
            <div className="flex items-center justify-between">
              <label className="inline-flex items-center gap-2 text-white/65">
                <span>Tint Color</span>
                <input
                  type="color"
                  value={background.color}
                  onChange={(e) => updateBackground({ color: e.target.value }, SLIDER_THROTTLE)}
                  className="h-4 w-6 cursor-pointer bg-transparent"
                />
              </label>
              <button
                type="button"
                onClick={() => updateBackground({ blur: !background.blur })}
                className={`rounded border px-2 py-0.5 transition-colors ${
                  background.blur
                    ? "border-sky-400/45 bg-sky-500/20 text-sky-200"
                    : "border-white/15 bg-white/5 text-white/55"
                }`}
              >
                Frosted Blur: {background.blur ? "On" : "Off"}
              </button>
            </div>

            <div>
              <div className="mb-0.5 flex items-center justify-between">
                <span className="text-white/65">Backdrop Opacity</span>
                <span className="font-mono text-sky-300">
                  {Math.round(background.opacity * 100)}%
                </span>
              </div>
              <input
                type="range"
                min={10}
                max={85}
                step={5}
                value={Math.round(background.opacity * 100)}
                onChange={(e) =>
                  updateBackground(
                    { opacity: Number(e.target.value) / 100 },
                    SLIDER_THROTTLE,
                  )
                }
                className="h-1.5 w-full cursor-pointer accent-sky-400"
              />
            </div>

            <div>
              <div className="mb-0.5 flex items-center justify-between">
                <span className="text-white/65">Inner Padding</span>
                <span className="font-mono text-sky-300">{background.padding}px</span>
              </div>
              <input
                type="range"
                min={0}
                max={32}
                step={2}
                value={background.padding}
                onChange={(e) =>
                  updateBackground({ padding: Number(e.target.value) }, SLIDER_THROTTLE)
                }
                className="h-1.5 w-full cursor-pointer accent-sky-400"
              />
            </div>

            <div>
              <div className="mb-0.5 flex items-center justify-between">
                <span className="text-white/65">Corner Radius</span>
                <span className="font-mono text-sky-300">{background.radius}px</span>
              </div>
              <input
                type="range"
                min={0}
                max={32}
                step={2}
                value={background.radius}
                onChange={(e) =>
                  updateBackground({ radius: Number(e.target.value) }, SLIDER_THROTTLE)
                }
                className="h-1.5 w-full cursor-pointer accent-sky-400"
              />
            </div>
          </div>
        )}
      </section>
    </>
  );
});
