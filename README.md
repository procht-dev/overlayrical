<p align="center">
  <img src="src-tauri/icons/icon.png" width="72" alt="Overlayrical icon" />
</p>

<h1 align="center">Overlayrical</h1>

<p align="center">
  Floating, click-through song lyrics for Windows.
</p>

<p align="center">
  <a href="https://github.com/procht-dev/overlayrical/releases"><img src="https://img.shields.io/github/v/release/procht-dev/overlayrical?label=release&color=brightgreen" alt="Latest release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT License" /></a>
</p>

https://github.com/user-attachments/assets/5e0b3634-8fba-4ed2-a7f9-36a7baf460ae

---

## Features

- Picks up whatever is playing in Spotify, YouTube Music, Apple Music, browsers, VLC, and other Windows media players with no account or login.
- Pulls synced lyrics from [LRCLIB](https://lrclib.net) and caches played tracks locally so downloaded or offline music still shows lyrics without internet.
- Stays click-through when locked, floating over your desktop, browser, or Borderless Windowed games while idling near 0% CPU.
- Safe to run over games. It's a normal Windows overlay, so it never touches game files or triggers anti-cheat.
- Romanizes Japanese, Korean, Chinese, and Cyrillic lyrics offline, either as a subtitle under the original line or in place of it.
- Customizable fonts (built-in presets, installed Windows fonts, or imported `.ttf`, `.otf`, `.woff`, and `.woff2` files), colors, outlines, album-art tinting, translucent backgrounds, line animations, track info, and a progress bar.
- Per-app layouts, an app blacklist, a built-in Lyrics Picker, custom `.lrc` paste, per-track timing offsets, optional start-on-boot, and signed in-app updates.

<p align="center">
  <img width="480" alt="Overlayrical Edit Mode displaying Japanese lyrics with romaji subtitles alongside the Settings panel" src="https://github.com/user-attachments/assets/462ca3d3-1c45-43fb-9831-84f8ba9a4831" />
</p>

<p align="center">
  <img width="480" alt="Customizing font family, size, opacity, and alignment in Overlayrical Edit Mode" src="https://github.com/user-attachments/assets/4a27f45b-89f7-4099-9aaf-9b71fb39e62f" />
</p>

---

## Install

Requires Windows 10 or 11 (64-bit) and the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (already preinstalled on Windows 11 and most Windows 10 PCs).

1. Download the latest `_x64-setup.exe` installer from the [Releases](https://github.com/procht-dev/overlayrical/releases) page and run it (installs per-user with no admin prompt).
2. Launch Overlayrical. Because the installer isn't code-signed yet, Windows SmartScreen may show a "Windows protected your PC" prompt on first launch. Click **More info**, then **Run anyway**.
3. Play a song in Spotify, YouTube Music, or any supported Windows player and lyrics will show up automatically.

> **Spotify Setup Tip:** If Spotify is playing but Overlayrical isn't picking it up, make sure **Media Overlay** is turned **On** under Spotify **Settings → Display** (and that Spotify Connect is set to **This computer**).

### Controls

| Action                                      | How                                                                                   |
| :------------------------------------------ | :------------------------------------------------------------------------------------ |
| Toggle Locked (click-through) and Edit Mode | Press `Ctrl + Shift + L` or left-click the System Tray icon                           |
| Move or resize the overlay                  | Drag the top bar or window edges while in Edit Mode                                   |
| Open Settings, Apps, or Lyrics              | Click the gear or **Lyrics** button in Edit Mode, or right-click the System Tray icon |
| Hide or quit                                | Right-click the System Tray icon                                                      |

---

## Troubleshooting

- **Spotify playing, but Overlayrical isn't picking it up (or stays stuck on the sample lyrics)?** Open Spotify's **Settings → Display** and make sure **Show desktop overlay when using media keys** is turned **On**, then restart Spotify if needed. Overlayrical reads tracks through Windows media controls, so Spotify won't show up if that toggle is off (press `Win + A` to check whether Windows itself shows your song card). If you have Spotify open on more than one PC at the same time (Spotify Connect), make sure playback is set to **This computer** in Spotify's bottom-right device picker.
- **Wrong song version or mismatched lyrics?** Sometimes a track matches a live recording, radio edit, remix, or unsynced entry instead of the studio version. Press `Ctrl + Shift + L`, open **Lyrics**, and pick the right match from LRCLIB. Your choice is saved permanently for that song.
- **Lyrics slightly early or late?** Open **Edit Mode → Settings** and adjust **This Track Offset** (`-100ms` / `+100ms`) for that specific song, or **Global Offset** to shift everything.
- **Song has no lyrics?** Lyrics come from the community-run [LRCLIB](https://lrclib.net) database, so brand-new, niche, or unreleased tracks might not be there yet. You can paste your own synced `.lrc` text under **Edit Mode → Lyrics → Paste Offline LRC**, and it stays saved offline.

---

## Known limitations

- Windows only for now (macOS and Linux support is on the future list).
- Games need to run in Borderless Windowed or Windowed mode. Exclusive Fullscreen hides standard Windows overlays.
- Windows SmartScreen may warn on first launch until the project qualifies for free open-source code signing.
- An internet connection is needed the first time a song plays to look up lyrics on LRCLIB. Cached or pasted lyrics work offline afterward.

---

## Privacy, data & uninstall

Overlayrical collects no telemetry or analytics and never asks for an account. The only network requests it makes are to `lrclib.net` when fetching lyrics and to GitHub Releases when checking for updates (which you can turn off anytime in Settings).

Settings and imported fonts live in `%APPDATA%\com.overlayrical.app`, and cached lyrics and manual overrides are stored in `%LOCALAPPDATA%\com.overlayrical.app\lyrics`. To uninstall, remove Overlayrical normally from Windows **Settings → Apps → Installed apps**.

---

## Under the hood & building from source

Overlayrical pairs a native Rust backend (reading Windows SMTC directly, with no DirectX/Vulkan hooking and offline Japanese MeCab/IPADIC parsing) with a lightweight React + WebView2 frontend for GPU-composited transitions.

<p align="center">
  <img src="https://img.shields.io/badge/Tauri%20v2-24C8DB?style=for-the-badge&logo=tauri&logoColor=white" alt="Tauri v2" />
  <img src="https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/React-20232A?style=for-the-badge&logo=react&logoColor=61DAFB" alt="React" />
  <img src="https://img.shields.io/badge/TypeScript-3178C6?style=for-the-badge&logo=typescript&logoColor=white" alt="TypeScript" />
</p>

To build locally, install Node.js, pnpm, Rust (`stable-x86_64-pc-windows-msvc`), and Visual Studio C++ Build Tools:

```powershell
pnpm install
pnpm tauri dev          # run in dev mode
pnpm build:installer    # build the Windows NSIS installer
```

---

## Feedback & support

Found a bug, a game where the overlay misbehaves, or a feature idea? Open an issue on [GitHub Issues](https://github.com/procht-dev/overlayrical/issues), or check the [Releases](https://github.com/procht-dev/overlayrical/releases) page to see what changed in recent builds.

Overlayrical is free and open-source with nothing locked behind a paywall. If it's been handy for you and you want to support future updates, tips on [Ko-fi](https://ko-fi.com/prochtdev) or [Patreon](https://www.patreon.com/cw/prochtdev) are always appreciated.

---

## Credits & license

- Synced lyrics are provided by [LRCLIB](https://lrclib.net).
- Released under the [MIT License](LICENSE). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for bundled open-source libraries and IPADIC dictionary attributions.
- Overlayrical is an independent open-source project and is not affiliated with, endorsed by, or sponsored by Spotify, YouTube, Apple, or LRCLIB.
