import { EditChrome } from "./components/EditChrome";
import { LyricDisplay } from "./components/LyricDisplay";
import { useLyricSync } from "./hooks/useLyricSync";
import { useMediaStatus } from "./hooks/useMediaStatus";
import { useOverlayMode } from "./hooks/useOverlayMode";
import { useSettings } from "./hooks/useSettings";

export function App() {
  const {
    status,
    settingsOpen,
    setSettingsOpen,
    setLocked,
    hideOverlay,
  } = useOverlayMode();
  const { media, lyrics } = useMediaStatus();
  const { settings, updateSetting, resetVisualSettings } = useSettings();
  const activeIndex = useLyricSync(media, lyrics, settings.offsetMs);

  const lyricView = (
    <LyricDisplay
      media={media}
      lyrics={lyrics}
      activeIndex={activeIndex}
      settings={settings}
      isLocked={status.isLocked}
    />
  );

  if (status.isLocked) {
    return (
      <main className="flex h-full w-full items-center justify-center bg-transparent px-2">
        {lyricView}
      </main>
    );
  }

  return (
    <main className="h-full w-full bg-transparent p-1">
      <EditChrome
        status={status}
        media={media}
        lyrics={lyrics}
        settings={settings}
        settingsOpen={settingsOpen}
        onToggleSettings={() => setSettingsOpen((open) => !open)}
        onUpdateSetting={updateSetting}
        onResetVisualSettings={resetVisualSettings}
        onLock={() => void setLocked(true)}
        onHide={() => void hideOverlay()}
      >
        {lyricView}
      </EditChrome>
    </main>
  );
}

export default App;
