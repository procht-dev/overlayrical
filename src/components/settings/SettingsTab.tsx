import { memo } from "react";
import { useMediaStatus } from "../../hooks/useMediaStatus";
import type { UpdateSettingOptions } from "../../hooks/useSettings";
import type { OverlaySettings } from "../../types/settings";
import { AppearanceSection } from "./AppearanceSection";
import { DockingSection } from "./DockingSection";
import { FontSection } from "./FontSection";
import { LyricsTransitionSection } from "./LyricsTransitionSection";
import { ProgressSection } from "./ProgressSection";
import { TimingAndProviderSection } from "./TimingAndProviderSection";

interface SettingsTabProps {
  settings: OverlaySettings;
  updateSetting: <K extends keyof OverlaySettings>(
    key: K,
    value: OverlaySettings[K],
    opts?: UpdateSettingOptions,
  ) => void;
  onSwitchToLyrics: () => void;
}

export const SettingsTab = memo(function SettingsTab({
  settings,
  updateSetting,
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

      <DockingSection
        dockMode={settings.dockMode}
        taskbarAlign={settings.taskbarAlign}
        taskbarWidth={settings.taskbarWidth}
        updateSetting={updateSetting}
      />

      <ProgressSection progressBar={settings.progressBar} updateSetting={updateSetting} />

      <TimingAndProviderSection
        settings={settings}
        media={media}
        lyrics={lyrics}
        updateSetting={updateSetting}
        onSwitchToLyrics={onSwitchToLyrics}
      />
    </div>
  );
});
