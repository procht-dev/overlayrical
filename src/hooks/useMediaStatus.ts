import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  EVENT_LYRICS_UPDATED,
  EVENT_MEDIA_STATE_CHANGED,
  type LyricsPayload,
  type MediaState,
} from "../types/media";

const DEFAULT_MEDIA: MediaState = {
  track: null,
  status: "stopped",
  positionMs: 0,
  anchorTimestampMs: 0,
  provider: "none",
};

const DEFAULT_LYRICS: LyricsPayload = {
  trackKey: "",
  status: "idle",
  lines: [],
  plainLyrics: null,
  source: null,
  error: null,
};

export function useMediaStatus(enabled = true) {
  const [media, setMedia] = useState<MediaState>(DEFAULT_MEDIA);
  const [lyrics, setLyrics] = useState<LyricsPayload>(DEFAULT_LYRICS);

  useEffect(() => {
    if (!enabled) return;
    let active = true;

    invoke<MediaState>("get_media_state")
      .then((initial) => {
        if (active) setMedia(initial);
      })
      .catch((err) => console.error("Failed to fetch media state:", err));

    invoke<LyricsPayload>("get_current_lyrics")
      .then((initial) => {
        if (active) setLyrics(initial);
      })
      .catch((err) => console.error("Failed to fetch current lyrics:", err));

    const unlistenMedia = listen<MediaState>(EVENT_MEDIA_STATE_CHANGED, (event) => {
      if (active) setMedia(event.payload);
    });

    const unlistenLyrics = listen<LyricsPayload>(EVENT_LYRICS_UPDATED, (event) => {
      if (active) setLyrics(event.payload);
    });

    return () => {
      active = false;
      void unlistenMedia.then((fn) => fn());
      void unlistenLyrics.then((fn) => fn());
    };
  }, [enabled]);

  return { media, lyrics };
}
