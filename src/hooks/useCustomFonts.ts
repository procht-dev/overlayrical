import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { FontSelection } from "../utils/fonts";

export interface ImportedFontInfo {
  familyName: string;
  fileName: string;
}

const EVENT_FONTS_UPDATED = "fonts://updated";

// Deduplicated registry of imported fonts already loaded into this window's document.fonts.
const loadedFontKeys = new Set<string>();
const inflightLoads = new Map<string, Promise<void>>();

export async function ensureImportedFontLoaded(
  familyName: string,
  fileName: string,
): Promise<void> {
  const key = `${familyName}::${fileName}`;
  if (loadedFontKeys.has(key)) return;

  const existing = inflightLoads.get(key);
  if (existing) return existing;

  const task = (async () => {
    try {
      const raw = await invoke<ArrayBuffer | Uint8Array | number[]>(
        "read_imported_font_bytes",
        { fileName },
      );
      const buffer: ArrayBuffer =
        raw instanceof ArrayBuffer
          ? raw
          : new Uint8Array(raw).slice().buffer;
      const face = new FontFace(familyName, buffer);
      const loaded = await face.load();
      document.fonts.add(loaded);
      loadedFontKeys.add(key);
    } catch (err) {
      console.error(`Failed to load imported font '${fileName}':`, err);
    } finally {
      inflightLoads.delete(key);
    }
  })();

  inflightLoads.set(key, task);
  return task;
}

/**
 * Lightweight hook for the main overlay window: lazily loads ONLY the currently
 * selected imported font file into `document.fonts` (zero wasted RAM for unused fonts).
 */
export function useActiveCustomFont(font: FontSelection) {
  useEffect(() => {
    if (font.source !== "imported" || !font.fileName || !font.value) {
      return;
    }
    void ensureImportedFontLoaded(font.value, font.fileName);
  }, [font.source, font.value, font.fileName]);
}

/**
 * Full font manager hook for SettingsWindow: enumerates installed system fonts
 * via Rust DirectWrite and manages user-imported `.ttf`/`.otf`/`.woff`/`.woff2` files.
 */
export function useFontLibrary(enabled = true) {
  const [systemFonts, setSystemFonts] = useState<string[]>([]);
  const [importedFonts, setImportedFonts] = useState<ImportedFontInfo[]>([]);
  const [loadingSystem, setLoadingSystem] = useState(false);
  const [fontError, setFontError] = useState<string | null>(null);

  const loadSystemFonts = useCallback(async (refresh = false) => {
    setLoadingSystem(true);
    setFontError(null);
    try {
      const list = await invoke<string[]>("list_system_fonts", { refresh });
      setSystemFonts(list);
    } catch (err) {
      setFontError(String(err));
    } finally {
      setLoadingSystem(false);
    }
  }, []);

  // Only list imported font metadata when visible — lazily load FontFace bytes on demand
  // instead of eagerly loading every multi-MB font file into WebView2 memory.
  useEffect(() => {
    if (!enabled) return;
    let active = true;

    invoke<ImportedFontInfo[]>("list_imported_fonts")
      .then((list) => {
        if (active) setImportedFonts(list);
      })
      .catch((err) => {
        if (active) setFontError(String(err));
      });

    const unlisten = listen<ImportedFontInfo[]>(EVENT_FONTS_UPDATED, (event) => {
      if (active) setImportedFonts(event.payload);
    });

    return () => {
      active = false;
      void unlisten.then((fn) => fn());
    };
  }, [enabled]);

  const importFontFile = useCallback(async (file: File): Promise<ImportedFontInfo | null> => {
    setFontError(null);
    try {
      const arrayBuffer = await file.arrayBuffer();
      const info = await invoke<ImportedFontInfo>("import_font_file", arrayBuffer, {
        headers: {
          "x-file-name": encodeURIComponent(file.name),
        },
      });
      await ensureImportedFontLoaded(info.familyName, info.fileName);
      return info;
    } catch (err) {
      setFontError(String(err));
      return null;
    }
  }, []);

  const deleteImportedFont = useCallback(async (fileName: string) => {
    setFontError(null);
    try {
      const remaining = await invoke<ImportedFontInfo[]>("delete_imported_font", {
        fileName,
      });
      setImportedFonts(remaining);
    } catch (err) {
      setFontError(String(err));
    }
  }, []);

  return {
    systemFonts,
    importedFonts,
    loadingSystem,
    fontError,
    loadSystemFonts,
    importFontFile,
    deleteImportedFont,
    ensureFontLoaded: ensureImportedFontLoaded,
  };
}
