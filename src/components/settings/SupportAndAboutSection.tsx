import { memo } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ExternalLink, Heart } from "lucide-react";
import { APP_VERSION, LRCLIB_URL, REPO_URL, SUPPORT_LINKS } from "../../config/links";

function openExternal(url: string) {
  void invoke("open_external_url", { url }).catch((err) => {
    console.error("Failed to open external link:", err);
  });
}

export const SupportAndAboutSection = memo(function SupportAndAboutSection() {
  return (
    <section className="space-y-2.5 border-t border-white/10 pt-2.5">
      {/* Voluntary Support Placeholder Panel (Store-compliant: strictly optional tips) */}
      <div className="space-y-1.5 rounded-lg border border-white/10 bg-white/[0.03] p-2 text-[10px]">
        <div className="flex items-center justify-between">
          <span className="inline-flex items-center gap-1 font-medium text-white/80">
            <Heart className="h-3 w-3 text-rose-400/85" />
            Support Overlayrical
          </span>
          <span className="rounded bg-white/10 px-1.5 py-0.5 text-[9px] text-white/55">
            100% Free
          </span>
        </div>
        <p className="text-[9px] leading-relaxed text-white/50">
          Overlayrical is free and open-source with no locked features. Optional tips help
          support future updates.
        </p>
        <div className="flex flex-wrap gap-1 pt-0.5">
          {SUPPORT_LINKS.map((item) =>
            item.url ? (
              <button
                key={item.id}
                type="button"
                onClick={() => openExternal(item.url!)}
                className="inline-flex cursor-pointer items-center gap-1 rounded border border-sky-400/35 bg-sky-500/15 px-2 py-0.5 text-[10px] font-medium text-sky-200 transition-colors hover:bg-sky-500/30 hover:text-white"
              >
                {item.label}
                <ExternalLink className="h-2.5 w-2.5 opacity-75" />
              </button>
            ) : (
              <span
                key={item.id}
                title="Donation link coming soon — configure in src/config/links.ts"
                className="inline-flex items-center gap-1 rounded border border-white/10 bg-white/5 px-2 py-0.5 text-[10px] text-white/40"
              >
                {item.label}
                <span className="text-[8px] uppercase tracking-wider text-white/30">Soon</span>
              </span>
            ),
          )}
        </div>
      </div>

      {/* LRCLIB Attribution & Non-Affiliation Disclaimer */}
      <div className="space-y-1 px-0.5 text-[9px] leading-relaxed text-white/45">
        <div className="flex flex-wrap items-center justify-between gap-1">
          <span>
            Synced lyrics powered by{" "}
            <button
              type="button"
              onClick={() => openExternal(LRCLIB_URL)}
              className="cursor-pointer font-medium text-sky-300/85 underline decoration-sky-300/40 underline-offset-2 hover:text-sky-200"
            >
              LRCLIB
            </button>
          </span>
          <button
            type="button"
            onClick={() => openExternal(REPO_URL)}
            className="inline-flex cursor-pointer items-center gap-0.5 font-mono text-white/55 hover:text-white/85"
          >
            v{APP_VERSION}
            <ExternalLink className="h-2.5 w-2.5" />
          </button>
        </div>
        <p className="text-[8.5px] text-white/35">
          Independent open-source utility (MIT License). Not affiliated with or endorsed by
          Spotify, YouTube, Apple, or LRCLIB.
        </p>
      </div>
    </section>
  );
});
