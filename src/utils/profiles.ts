import type { OverlaySettings } from "../types/settings.ts";

export interface EffectiveProfileResult {
  isBlacklisted: boolean;
  activeProfileApp: string | null;
  effectiveSettings: OverlaySettings;
}

export function normalizeProcessName(raw: string | undefined | null): string {
  return (raw ?? "").trim().toLowerCase();
}

/**
 * Resolves whether the current foreground process is blacklisted and merges any
 * matching per-app layout/style profile on top of the user's base settings.
 */
export function resolveEffectiveSettings(
  base: OverlaySettings,
  foregroundProcess: string | undefined | null,
): EffectiveProfileResult {
  const proc = normalizeProcessName(foregroundProcess);
  if (!proc) {
    return {
      isBlacklisted: false,
      activeProfileApp: null,
      effectiveSettings: base,
    };
  }

  const isBlacklisted = base.blacklistedApps.some(
    (item) => normalizeProcessName(item) === proc,
  );

  const profileEntry = Object.entries(base.appProfiles).find(
    ([key]) => normalizeProcessName(key) === proc,
  );

  if (!profileEntry) {
    return {
      isBlacklisted,
      activeProfileApp: null,
      effectiveSettings: base,
    };
  }

  const [profileApp, override] = profileEntry;
  return {
    isBlacklisted,
    activeProfileApp: profileApp,
    effectiveSettings: {
      ...base,
      dockMode: override.dockMode ?? base.dockMode,
      fontSize: override.fontSize ?? base.fontSize,
      opacity: override.opacity ?? base.opacity,
      alignment: override.alignment ?? base.alignment,
      contextLineMode: override.contextLineMode ?? base.contextLineMode,
      windowBounds:
        override.windowBounds !== undefined ? override.windowBounds : base.windowBounds,
    },
  };
}

/**
 * Converts a `#RRGGBB` hex string + alpha (`0..1`) into CSS `rgba(r, g, b, a)`.
 */
export function hexToRgba(hex: string, alpha: number): string {
  const clean = hex.trim().replace(/^#/, "");
  if (clean.length !== 6 || !/^[0-9a-fA-F]{6}$/.test(clean)) {
    return `rgba(10, 10, 10, ${alpha})`;
  }
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  return `rgba(${r}, ${g}, ${b}, ${Math.max(0, Math.min(1, alpha))})`;
}

/**
 * Builds crisp multi-directional CSS text-shadow combining outline stroke width + legibility drop shadow.
 */
export function buildOutlineTextShadow(
  outlineColor: string,
  outlineWidth: number,
  isActive: boolean,
): string {
  const layers: string[] = [];
  if (outlineWidth > 0) {
    const w = Math.min(3, Math.max(0.5, outlineWidth));
    const offsets = [
      [-w, 0],
      [w, 0],
      [0, -w],
      [0, w],
      [-w, -w],
      [w, -w],
      [-w, w],
      [w, w],
    ];
    for (const [ox, oy] of offsets) {
      layers.push(`${ox}px ${oy}px 0 ${outlineColor}`);
    }
  }

  if (isActive) {
    layers.push(
      `0 1px 2px ${hexToRgba(outlineColor, 0.95)}`,
      `0 2px 8px ${hexToRgba(outlineColor, 0.8)}`,
      `0 0 18px ${hexToRgba(outlineColor, 0.55)}`,
    );
  } else {
    layers.push(
      `0 1px 2px ${hexToRgba(outlineColor, 0.9)}`,
      `0 2px 6px ${hexToRgba(outlineColor, 0.7)}`,
    );
  }

  return layers.join(", ");
}
