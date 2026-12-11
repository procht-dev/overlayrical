export type FontSource = "builtin" | "system" | "imported";

export interface FontSelection {
  source: FontSource;
  /** Built-in preset id, Windows family name, or imported family name */
  value: string;
  /** Stored filename inside app_data_dir/fonts when source === "imported" */
  fileName?: string;
}

export interface BuiltinFontPreset {
  id: string;
  label: string;
  cssFamily: string;
}

export const DEFAULT_FONT: FontSelection = {
  source: "builtin",
  value: "system",
};

export const BUILTIN_FONT_PRESETS: readonly BuiltinFontPreset[] = [
  {
    id: "system",
    label: "System Default",
    cssFamily: 'system-ui, "Segoe UI", -apple-system, sans-serif',
  },
  {
    id: "geometric",
    label: "Geometric Modern",
    cssFamily: '"Bahnschrift", "Segoe UI Variable", system-ui, sans-serif',
  },
  {
    id: "humanist",
    label: "Clean Humanist",
    cssFamily: '"Trebuchet MS", "Segoe UI", sans-serif',
  },
  {
    id: "rounded",
    label: "Soft Sans",
    cssFamily: '"Segoe UI Variable Display", "Calibri", system-ui, sans-serif',
  },
  {
    id: "serif",
    label: "Classic Serif",
    cssFamily: '"Georgia", "Cambria", serif',
  },
  {
    id: "editorial",
    label: "Editorial Serif",
    cssFamily: '"Palatino Linotype", "Book Antiqua", Georgia, serif',
  },
  {
    id: "mono",
    label: "Crisp Monospace",
    cssFamily: '"Cascadia Mono", "Consolas", "Courier New", monospace',
  },
  {
    id: "display",
    label: "Bold Display",
    cssFamily: '"Segoe UI Black", "Arial Black", Impact, sans-serif',
  },
];

function quoteCssFontFamily(name: string): string {
  const escaped = name.replace(/\\/g, "\\\\").replace(/"/g, '\\"');
  return `"${escaped}"`;
}

/**
 * Resolves a `FontSelection` into a safe CSS `font-family` stack.
 */
export function resolveFontFamilyCss(selection: FontSelection | undefined | null): string {
  if (!selection || !selection.value.trim()) {
    return BUILTIN_FONT_PRESETS[0].cssFamily;
  }

  if (selection.source === "builtin") {
    const preset = BUILTIN_FONT_PRESETS.find((p) => p.id === selection.value);
    return preset ? preset.cssFamily : BUILTIN_FONT_PRESETS[0].cssFamily;
  }

  return `${quoteCssFontFamily(selection.value.trim())}, system-ui, "Segoe UI", sans-serif`;
}

/**
 * Returns a human-readable label for the selected font.
 */
export function getFontDisplayLabel(selection: FontSelection | undefined | null): string {
  if (!selection || !selection.value.trim()) {
    return BUILTIN_FONT_PRESETS[0].label;
  }

  if (selection.source === "builtin") {
    const preset = BUILTIN_FONT_PRESETS.find((p) => p.id === selection.value);
    return preset ? preset.label : BUILTIN_FONT_PRESETS[0].label;
  }

  return selection.value.trim();
}
