import { memo } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowUpCircle, Download, ExternalLink, RefreshCw, X } from "lucide-react";
import type { UpdateState } from "../../types/updater";

interface UpdateBannerProps {
  update: UpdateState;
  onInstall: () => void;
  onSkip: (version: string) => void;
}

function formatMegabytes(bytes: number): string {
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export const UpdateBanner = memo(function UpdateBanner({
  update,
  onInstall,
  onSkip,
}: UpdateBannerProps) {
  if (!update.supported) {
    return null;
  }

  const isBusy = update.status === "downloading" || update.status === "installing";
  const isAvailable =
    update.status === "available" && Boolean(update.availableVersion) && !update.dismissed;

  if (!isBusy && !isAvailable) {
    return null;
  }

  const version = update.availableVersion ?? "";
  const pct = update.progressPercent ?? 0;

  const openReleaseNotes = () => {
    if (!update.releaseUrl) return;
    void invoke("open_external_url", { url: update.releaseUrl }).catch((err) => {
      console.error("Failed to open release notes:", err);
    });
  };

  return (
    <div className="shrink-0 border-b border-emerald-400/25 bg-emerald-500/10 px-3 py-2 text-[10px]">
      <div className="flex items-start justify-between gap-2">
        <div className="flex items-center gap-1.5 font-medium text-emerald-200">
          {isBusy ? (
            <RefreshCw className="h-3.5 w-3.5 shrink-0 animate-spin text-emerald-300" />
          ) : (
            <ArrowUpCircle className="h-3.5 w-3.5 shrink-0 text-emerald-300" />
          )}
          <span>
            {update.status === "installing"
              ? `Installing v${version}...`
              : update.status === "downloading"
                ? `Downloading v${version}...`
                : `Update v${version} available`}
          </span>
        </div>

        {!isBusy && version && (
          <button
            type="button"
            onClick={() => onSkip(version)}
            title="Skip this version until the next release"
            className="cursor-pointer rounded p-0.5 text-emerald-200/60 transition-colors hover:bg-white/10 hover:text-white"
          >
            <X className="h-3 w-3" />
          </button>
        )}
      </div>

      {update.releaseNotes && !isBusy && (
        <p className="lyric-scrollbar mt-1 max-h-14 overflow-y-auto whitespace-pre-line text-[9.5px] leading-relaxed text-white/70">
          {update.releaseNotes}
        </p>
      )}

      {isBusy ? (
        <div className="mt-2 space-y-1">
          <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/15">
            <div
              className="h-full rounded-full bg-emerald-400 transition-all duration-150"
              style={{ width: `${Math.max(4, Math.min(100, pct))}%` }}
            />
          </div>
          <div className="flex items-center justify-between font-mono text-[9px] text-emerald-100/80">
            <span>
              {update.status === "installing"
                ? "Launching installer & restarting..."
                : update.totalBytes
                  ? `${formatMegabytes(update.downloadedBytes)} / ${formatMegabytes(update.totalBytes)}`
                  : formatMegabytes(update.downloadedBytes)}
            </span>
            <span>{pct}%</span>
          </div>
        </div>
      ) : (
        <div className="mt-2 flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            onClick={onInstall}
            className="inline-flex cursor-pointer items-center gap-1 rounded border border-emerald-400/50 bg-emerald-500/25 px-2 py-0.5 text-[10px] font-medium text-emerald-100 transition-colors hover:bg-emerald-500/40 hover:text-white"
          >
            <Download className="h-3 w-3" />
            Update &amp; Restart
          </button>
          {update.releaseUrl && (
            <button
              type="button"
              onClick={openReleaseNotes}
              className="inline-flex cursor-pointer items-center gap-1 rounded border border-white/15 bg-white/5 px-2 py-0.5 text-[10px] text-white/75 transition-colors hover:bg-white/15 hover:text-white"
            >
              Release Notes
              <ExternalLink className="h-2.5 w-2.5" />
            </button>
          )}
          {version && (
            <button
              type="button"
              onClick={() => onSkip(version)}
              className="ml-auto cursor-pointer px-1 text-[9.5px] text-white/45 transition-colors hover:text-white/80"
            >
              Skip
            </button>
          )}
        </div>
      )}
    </div>
  );
});
