import { memo } from "react";
import { useMediaStatus } from "../../hooks/useMediaStatus";
import type { UpdateSettingOptions } from "../../hooks/useSettings";
import type { OverlaySettings } from "../../types/settings";
import type { UpdateState } from "../../types/updater";
import { AppearanceSection } from "./AppearanceSection";
import { FontSection } from "./FontSection";
import { LyricsTransitionSection } from "./LyricsTransitionSection";
import { ProgressSection } from "./ProgressSection";
import { SupportAndAboutSection } from "./SupportAndAboutSection";
import { TimingAndStatusSection } from "./TimingAndStatusSection";
import { TrackInfoSection } from "./TrackInfoSection";

interface SettingsTabProps {
  settings: OverlaySettings;
  updateSetting: <K extends keyof OverlaySettings>(
    key: K,
    value: OverlaySettings[K],
    opts?: UpdateSettingOptions,
  ) => void;
  updateState: UpdateState;
  onCheckForUpdates: () => void;
  onSwitchToLyrics: () => void;
}

export const SettingsTab = memo(function SettingsTab({
  settings,
  updateSetting,
  updateState,
  onCheckForUpdates,
  onSwitchToLyrics,
}: SettingsTabProps) {
  const { media, lyrics } = useMediaStatus(true);

  return (
    <div className="lyric-scrollbar flex-1 space-y-3 overflow-y-auto p-3 text-[11px] text-white/85">
      <FontSection
        font={settings.font}
        fontSize={settings.fontSize}
        opacity={settings.opacity}
        alignment={settings.alignment}
        updateSetting={updateSetting}
      />

      <AppearanceSection
        theme={settings.theme}
        background={settings.background}
        trackAccentColor={media.track?.accentColor}
        updateSetting={updateSetting}
      />

      <LyricsTransitionSection
        contextLineMode={settings.contextLineMode}
        previousLineCount={settings.previousLineCount}
        upcomingLineCount={settings.upcomingLineCount}
        romanizationMode={settings.romanizationMode}
        transitionStyle={settings.transitionStyle}
        updateSetting={updateSetting}
      />

      <TrackInfoSection trackInfo={settings.trackInfo} updateSetting={updateSetting} />

      <ProgressSection progressBar={settings.progressBar} updateSetting={updateSetting} />

      <TimingAndStatusSection
        offsetMs={settings.offsetMs}
        hideWhenNotPlaying={settings.hideWhenNotPlaying}
        autoCheckUpdates={settings.autoCheckUpdates}
        plainLyricsMode={settings.plainLyricsMode}
        showInstrumental={settings.showInstrumental}
        media={media}
        lyrics={lyrics}
        updateState={updateState}
        updateSetting={updateSetting}
        onCheckForUpdates={onCheckForUpdates}
        onSwitchToLyrics={onSwitchToLyrics}
      />

      <SupportAndAboutSection />
    </div>
  );
});
