import { memo, useEffect, useMemo, useRef, useState } from "react";
import {
  AlignCenter,
  AlignLeft,
  AlignRight,
  ChevronDown,
  ChevronUp,
  RefreshCw,
  Search,
  Trash2,
  Upload,
} from "lucide-react";
import { useActiveCustomFont, useFontLibrary } from "../../hooks/useCustomFonts";
import type { UpdateSettingOptions } from "../../hooks/useSettings";
import type { OverlaySettings, TextAlignment } from "../../types/settings";
import {
  BUILTIN_FONT_PRESETS,
  DEFAULT_FONT,
  getFontDisplayLabel,
  resolveFontFamilyCss,
  type FontSelection,
} from "../../utils/fonts";

const SLIDER_THROTTLE: UpdateSettingOptions = { throttlePersistMs: 150 };

interface FontSectionProps {
  font: FontSelection;
  fontSize: number;
  opacity: number;
  alignment: TextAlignment;
  updateSetting: <K extends keyof OverlaySettings>(
    key: K,
    value: OverlaySettings[K],
    opts?: UpdateSettingOptions,
  ) => void;
}

export const FontSection = memo(function FontSection({
  font,
  fontSize,
  opacity,
  alignment,
  updateSetting,
}: FontSectionProps) {
  const {
    systemFonts,
    importedFonts,
    loadingSystem,
    fontError,
    loadSystemFonts,
    importFontFile,
    deleteImportedFont,
    ensureFontLoaded,
  } = useFontLibrary(true);

  useActiveCustomFont(font);

  const [fontBrowserOpen, setFontBrowserOpen] = useState(false);
  const [fontSearch, setFontSearch] = useState("");
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const hasAutoLoadedSystemRef = useRef(false);

  useEffect(() => {
    if (
      fontBrowserOpen &&
      systemFonts.length === 0 &&
      !loadingSystem &&
      !hasAutoLoadedSystemRef.current
    ) {
      hasAutoLoadedSystemRef.current = true;
      void loadSystemFonts(false);
    }
  }, [fontBrowserOpen, systemFonts.length, loadingSystem, loadSystemFonts]);

  const filteredSystemFonts = useMemo(() => {
    const q = fontSearch.trim().toLowerCase();
    const list = q
      ? systemFonts.filter((name) => name.toLowerCase().includes(q))
      : systemFonts;
    return list.slice(0, 80);
  }, [systemFonts, fontSearch]);

  const selectFont = (next: FontSelection) => {
    updateSetting("font", next);
  };

  const handleImportFontFile = async (file: File | undefined) => {
    if (!file) return;
    const imported = await importFontFile(file);
    if (imported) {
      selectFont({
        source: "imported",
        value: imported.familyName,
        fileName: imported.fileName,
      });
    }
  };

  const handleDeleteImportedFont = async (fileName: string) => {
    await deleteImportedFont(fileName);
    if (font.source === "imported" && font.fileName === fileName) {
      selectFont({ ...DEFAULT_FONT });
    }
  };

  const activeFontLabel = getFontDisplayLabel(font);
  const activeFontCss = resolveFontFamilyCss(font);

  return (
    <section className="space-y-2">
      <div className="space-y-1.5">
        <div className="flex items-center justify-between">
          <span className="text-white/65">Font Family</span>
          <span
            className="max-w-[175px] truncate text-[10px] text-sky-300"
            style={{ fontFamily: activeFontCss }}
            title={activeFontLabel}
          >
            {activeFontLabel}
          </span>
        </div>

        <select
          value={font.source === "builtin" ? font.value : "__custom__"}
          onChange={(e) => {
            if (e.target.value !== "__custom__") {
              selectFont({ source: "builtin", value: e.target.value });
            }
          }}
          className="w-full rounded border border-white/15 bg-neutral-900 px-2 py-1 text-[11px] text-white outline-none focus:border-sky-400"
        >
          {BUILTIN_FONT_PRESETS.map((preset) => (
            <option key={preset.id} value={preset.id}>
              {preset.label}
            </option>
          ))}
          {font.source !== "builtin" && (
            <option value="__custom__">
              {font.source === "imported" ? "Imported: " : "Installed: "}
              {activeFontLabel}
            </option>
          )}
        </select>

        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => setFontBrowserOpen((o) => !o)}
            className="flex flex-1 items-center justify-between rounded border border-white/15 bg-white/5 px-2 py-1 text-[10px] text-white/75 transition-colors hover:bg-white/10 hover:text-white"
          >
            <span>Browse Downloaded / Installed Fonts</span>
            {fontBrowserOpen ? (
              <ChevronUp className="h-3 w-3" />
            ) : (
              <ChevronDown className="h-3 w-3" />
            )}
          </button>

          <input
            ref={fileInputRef}
            type="file"
            accept=".ttf,.otf,.woff,.woff2"
            className="hidden"
            onChange={(e) => {
              const file = e.target.files?.[0];
              void handleImportFontFile(file);
              e.target.value = "";
            }}
          />
          <button
            type="button"
            onClick={() => fileInputRef.current?.click()}
            title="Import downloaded .ttf, .otf, .woff, or .woff2 file"
            className="inline-flex items-center gap-1 rounded border border-sky-400/35 bg-sky-500/20 px-2 py-1 text-[10px] font-medium text-sky-200 transition-colors hover:bg-sky-500/35"
          >
            <Upload className="h-3 w-3" />
            Import
          </button>
        </div>

        {fontError && (
          <p className="rounded bg-amber-500/15 px-2 py-1 text-[10px] text-amber-200">
            {fontError}
          </p>
        )}

        {importedFonts.length > 0 && (
          <div className="flex flex-wrap gap-1 pt-0.5">
            {importedFonts.map((f) => {
              const isSelected = font.source === "imported" && font.fileName === f.fileName;
              return (
                <div
                  key={f.fileName}
                  className={`inline-flex items-center gap-1 rounded border px-1.5 py-0.5 text-[10px] ${
                    isSelected
                      ? "border-sky-400/60 bg-sky-500/25 text-sky-100"
                      : "border-white/15 bg-white/5 text-white/75"
                  }`}
                >
                  <button
                    type="button"
                    onMouseEnter={() => void ensureFontLoaded(f.familyName, f.fileName)}
                    onClick={() => {
                      void ensureFontLoaded(f.familyName, f.fileName);
                      selectFont({
                        source: "imported",
                        value: f.familyName,
                        fileName: f.fileName,
                      });
                    }}
                    style={{
                      fontFamily: resolveFontFamilyCss({
                        source: "imported",
                        value: f.familyName,
                        fileName: f.fileName,
                      }),
                    }}
                    className="max-w-[140px] truncate hover:text-white"
                  >
                    {f.familyName}
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleDeleteImportedFont(f.fileName)}
                    title={`Remove ${f.fileName}`}
                    className="text-white/45 hover:text-rose-300"
                  >
                    <Trash2 className="h-2.5 w-2.5" />
                  </button>
                </div>
              );
            })}
          </div>
        )}

        {fontBrowserOpen && (
          <div className="space-y-1.5 rounded border border-white/15 bg-black/35 p-2">
            <div className="flex items-center gap-1">
              <div className="relative flex-1">
                <Search className="pointer-events-none absolute left-1.5 top-1.5 h-3 w-3 text-white/45" />
                <input
                  type="text"
                  value={fontSearch}
                  onChange={(e) => setFontSearch(e.target.value)}
                  placeholder="Search installed fonts..."
                  className="w-full rounded border border-white/15 bg-black/40 py-1 pl-6 pr-2 text-[10px] text-white outline-none focus:border-sky-400"
                />
              </div>
              <button
                type="button"
                onClick={() => void loadSystemFonts(true)}
                disabled={loadingSystem}
                title="Refresh installed Windows fonts"
                className="rounded border border-white/15 bg-white/5 p-1 text-white/70 hover:bg-white/15 hover:text-white disabled:opacity-50"
              >
                <RefreshCw className={`h-3 w-3 ${loadingSystem ? "animate-spin" : ""}`} />
              </button>
            </div>

            <div className="lyric-scrollbar max-h-32 space-y-0.5 overflow-y-auto pr-1">
              {loadingSystem && systemFonts.length === 0 ? (
                <p className="py-2 text-center text-[10px] text-white/50">
                  Scanning installed fonts...
                </p>
              ) : filteredSystemFonts.length === 0 ? (
                <p className="py-2 text-center text-[10px] text-white/50">
                  No matching installed fonts. Use Import to load a .ttf/.otf/.woff2 file.
                </p>
              ) : (
                filteredSystemFonts.map((family) => {
                  const isSelected = font.source === "system" && font.value === family;
                  return (
                    <button
                      key={family}
                      type="button"
                      onClick={() => selectFont({ source: "system", value: family })}
                      style={{
                        fontFamily: resolveFontFamilyCss({
                          source: "system",
                          value: family,
                        }),
                      }}
                      className={`block w-full truncate rounded px-2 py-1 text-left text-[11px] transition-colors ${
                        isSelected
                          ? "bg-sky-500/30 text-sky-100"
                          : "text-white/80 hover:bg-white/10 hover:text-white"
                      }`}
                    >
                      {family}
                    </button>
                  );
                })
              )}
            </div>
          </div>
        )}
      </div>

      <div>
        <div className="mb-1 flex items-center justify-between">
          <span className="text-white/65">Font Size</span>
          <span className="font-mono text-[10px] text-sky-300">{fontSize}px</span>
        </div>
        <input
          type="range"
          min={16}
          max={42}
          step={1}
          value={fontSize}
          onChange={(e) => updateSetting("fontSize", Number(e.target.value), SLIDER_THROTTLE)}
          className="h-1.5 w-full cursor-pointer accent-sky-400"
        />
      </div>

      <div>
        <div className="mb-1 flex items-center justify-between">
          <span className="text-white/65">Text Opacity</span>
          <span className="font-mono text-[10px] text-sky-300">{Math.round(opacity * 100)}%</span>
        </div>
        <input
          type="range"
          min={30}
          max={100}
          step={5}
          value={Math.round(opacity * 100)}
          onChange={(e) =>
            updateSetting("opacity", Number(e.target.value) / 100, SLIDER_THROTTLE)
          }
          className="h-1.5 w-full cursor-pointer accent-sky-400"
        />
      </div>

      <div className="flex items-center justify-between">
        <span className="text-white/65">Alignment</span>
        <div className="inline-flex rounded border border-white/15 bg-white/5 p-0.5">
          {(
            [
              ["left", AlignLeft],
              ["center", AlignCenter],
              ["right", AlignRight],
            ] as Array<[TextAlignment, typeof AlignLeft]>
          ).map(([value, Icon]) => (
            <button
              key={value}
              type="button"
              onClick={() => updateSetting("alignment", value)}
              title={`Align ${value}`}
              className={`rounded px-2 py-0.5 transition-colors ${
                alignment === value
                  ? "bg-sky-500/35 text-sky-200"
                  : "text-white/60 hover:text-white"
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
            </button>
          ))}
        </div>
      </div>
    </section>
  );
});
