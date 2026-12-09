import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Check, Loader2, RotateCcw, Search, X } from "lucide-react";
import type {
  LyricsCandidateSummary,
  LyricsPayload,
  TrackInfo,
} from "../types/media";

interface LyricPickerModalProps {
  track: TrackInfo | null;
  lyrics: LyricsPayload;
  onClose: () => void;
}

function formatDuration(sec: number | null): string {
  if (sec === null || sec <= 0) return "--:--";
  const mins = Math.floor(sec / 60);
  const rem = sec % 60;
  return `${mins}:${rem.toString().padStart(2, "0")}`;
}

export function LyricPickerModal({
  track,
  lyrics,
  onClose,
}: LyricPickerModalProps) {
  const [tab, setTab] = useState<"search" | "paste">("search");
  const [query, setQuery] = useState("");
  const [candidates, setCandidates] = useState<LyricsCandidateSummary[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selectingId, setSelectingId] = useState<number | null>(null);
  const [customLrc, setCustomLrc] = useState("");

  const runSearch = useCallback(async (customQuery?: string) => {
    setLoading(true);
    setError(null);
    try {
      const results = await invoke<LyricsCandidateSummary[]>(
        "search_lyrics_candidates",
        { query: customQuery?.trim() ? customQuery.trim() : null },
      );
      setCandidates(results);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (track) {
      setQuery(`${track.artist} ${track.title}`.trim());
      void runSearch();
    } else {
      setCandidates([]);
    }
  }, [track?.artist, track?.title, runSearch]);

  const handleSelect = async (recordId: number) => {
    setSelectingId(recordId);
    setError(null);
    try {
      await invoke<LyricsPayload>("select_lyrics_candidate", { recordId });
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSelectingId(null);
    }
  };

  const handleApplyCustom = async () => {
    if (!customLrc.trim()) return;
    setLoading(true);
    setError(null);
    try {
      await invoke<LyricsPayload>("apply_custom_lrc", { rawText: customLrc });
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const handleResetAuto = async () => {
    setLoading(true);
    setError(null);
    try {
      await invoke<LyricsPayload>("clear_lyrics_override");
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="lyric-scrollbar absolute inset-2 z-30 flex flex-col overflow-hidden rounded-lg border border-white/25 bg-neutral-900/95 p-3 text-xs text-white shadow-2xl backdrop-blur-md">
      {/* Header */}
      <div className="mb-2 flex items-center justify-between border-b border-white/10 pb-1.5">
        <div className="min-w-0">
          <span className="font-semibold text-white/95">Select Lyrics</span>
          {track && (
            <span className="ml-2 truncate text-[10px] text-white/55">
              {track.title} — {track.artist}
            </span>
          )}
        </div>
        <div className="flex items-center gap-1">
          {lyrics.manualOverride && (
            <button
              type="button"
              onClick={() => void handleResetAuto()}
              title="Revert to automatic matching"
              className="inline-flex items-center gap-1 rounded bg-white/10 px-1.5 py-0.5 text-[10px] text-amber-200 hover:bg-white/20"
            >
              <RotateCcw className="h-3 w-3" />
              Reset Auto
            </button>
          )}
          <button
            type="button"
            onClick={onClose}
            className="rounded p-0.5 text-white/60 hover:bg-white/10 hover:text-white"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {!track ? (
        <p className="py-4 text-center text-[11px] text-white/55">
          Play a track to search or pin lyrics for it.
        </p>
      ) : (
        <>
          {/* Mode Tabs */}
          <div className="mb-2 flex items-center gap-1 text-[10px]">
            <button
              type="button"
              onClick={() => setTab("search")}
              className={`rounded px-2 py-1 font-medium transition-colors ${
                tab === "search"
                  ? "bg-sky-500/30 text-sky-200"
                  : "bg-white/5 text-white/60 hover:text-white"
              }`}
            >
              Search LRCLIB
            </button>
            <button
              type="button"
              onClick={() => setTab("paste")}
              className={`rounded px-2 py-1 font-medium transition-colors ${
                tab === "paste"
                  ? "bg-sky-500/30 text-sky-200"
                  : "bg-white/5 text-white/60 hover:text-white"
              }`}
            >
              Paste Offline LRC
            </button>
          </div>

          {error && (
            <p className="mb-2 rounded bg-amber-500/15 px-2 py-1 text-[10px] text-amber-200">
              {error}
            </p>
          )}

          {tab === "search" ? (
            <div className="flex min-h-0 flex-1 flex-col gap-2">
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  void runSearch(query);
                }}
                className="flex items-center gap-1"
              >
                <input
                  type="text"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder="Search artist & track..."
                  className="min-w-0 flex-1 rounded border border-white/15 bg-black/40 px-2 py-1 text-[11px] text-white outline-none focus:border-sky-400"
                />
                <button
                  type="submit"
                  disabled={loading}
                  className="inline-flex items-center gap-1 rounded bg-sky-500/30 px-2.5 py-1 text-[11px] font-medium text-sky-100 hover:bg-sky-500/45 disabled:opacity-50"
                >
                  {loading ? (
                    <Loader2 className="h-3 w-3 animate-spin" />
                  ) : (
                    <Search className="h-3 w-3" />
                  )}
                  Search
                </button>
              </form>

              <div className="lyric-scrollbar flex-1 space-y-1 overflow-y-auto pr-1">
                {!loading && candidates.length === 0 ? (
                  <p className="py-3 text-center text-[11px] text-white/50">
                    No LRCLIB candidates found. Try simplifying the query or paste LRC text.
                  </p>
                ) : (
                  candidates.map((cand) => (
                    <button
                      key={cand.id}
                      type="button"
                      disabled={selectingId !== null}
                      onClick={() => void handleSelect(cand.id)}
                      className="flex w-full items-start justify-between gap-2 rounded border border-white/10 bg-white/5 px-2 py-1.5 text-left transition-colors hover:border-sky-400/50 hover:bg-white/10 disabled:opacity-50"
                    >
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-1.5">
                          <span className="truncate font-medium text-white/95">
                            {cand.trackName}
                          </span>
                          <span
                            className={`shrink-0 rounded px-1 py-0.2 text-[9px] font-medium ${
                              cand.hasSynced
                                ? "bg-emerald-500/20 text-emerald-300"
                                : cand.instrumental
                                  ? "bg-purple-500/20 text-purple-200"
                                  : "bg-white/10 text-white/65"
                            }`}
                          >
                            {cand.hasSynced
                              ? "Synced"
                              : cand.instrumental
                                ? "Instrumental"
                                : "Plain"}
                          </span>
                        </div>
                        <p className="truncate text-[10px] text-white/65">
                          {cand.artistName}
                          {cand.albumName ? ` • ${cand.albumName}` : ""}
                        </p>
                        {cand.previewLine && (
                          <p className="truncate text-[10px] italic text-white/45">
                            “{cand.previewLine}”
                          </p>
                        )}
                      </div>
                      <div className="flex shrink-0 items-center gap-1 text-[10px] font-mono text-white/60">
                        <span>{formatDuration(cand.durationSec)}</span>
                        {selectingId === cand.id ? (
                          <Loader2 className="h-3 w-3 animate-spin text-sky-300" />
                        ) : (
                          <Check className="h-3 w-3 text-white/30" />
                        )}
                      </div>
                    </button>
                  ))
                )}
              </div>
            </div>
          ) : (
            <div className="flex min-h-0 flex-1 flex-col gap-2">
              <textarea
                value={customLrc}
                onChange={(e) => setCustomLrc(e.target.value)}
                placeholder="[00:12.34] Paste LRC synced or plain lyrics for offline playback..."
                className="lyric-scrollbar min-h-0 flex-1 resize-none rounded border border-white/15 bg-black/40 p-2 font-mono text-[10px] text-white outline-none focus:border-sky-400"
              />
              <div className="flex justify-end">
                <button
                  type="button"
                  disabled={!customLrc.trim() || loading}
                  onClick={() => void handleApplyCustom()}
                  className="rounded bg-sky-500/35 px-3 py-1 text-[11px] font-medium text-sky-100 hover:bg-sky-500/50 disabled:opacity-50"
                >
                  Save &amp; Pin Offline
                </button>
              </div>
            </div>
          )}
        </>
      )}
    </div>
  );
}
