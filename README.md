# Overlayrical

A lightweight, transparent, always-on-top, click-through desktop lyrics overlay built with **Tauri v2**, **Rust**, **React + TypeScript**, and **Tailwind CSS**.

Designed to float cleanly over Borderless Windowed games and desktop apps with near-zero idle CPU and no graphics hooking or DLL injection.

---

## Features

- **Transparent & Click-Through by Default:** All mouse clicks pass straight through to the game or app underneath in Locked mode.
- **Zero-Auth Windows Media Tracking (SMTC):** Automatically detects Spotify, YouTube Music / YouTube (browsers), Apple Music for Windows, VLC, and other SMTC players with automatic YouTube/Topic title cleanup and event-driven updates (0% idle polling).
- **Optional Spotify Web API Provider:** Supports OAuth 2.0 PKCE login (`http://127.0.0.1:43821/callback`) for higher-precision timestamps or non-Windows platforms.
- **Synced Lyrics, Per-Track Offsets & Offline Caching (LRCLIB):** Fetches synced LRC lyrics with smart variant scoring, per-song `±ms` timing offsets, a built-in **Lyrics** picker to fix mismatched tracks, manual `.lrc` paste, and a local disk cache so previously played songs work offline.
- **Offline Romanization:** Automatic script detection and offline romanization for **Japanese (Kanji + Kana)**, **Korean (Hangul)**, **Chinese (Pinyin)**, and **Cyrillic** (`Off` / `Subtitle` / `Replace`).
- **Customizable Overlay, Colors, Taskbar Dock & Per-App Profiles:**
  - Separate, taskbar-aware **Settings / Apps / Lyrics** window that reacts to overlay placement (opens upward when placed at the bottom of the screen).
  - Custom font selector supporting built-in presets, installed Windows fonts, and imported `.ttf` / `.otf` / `.woff` / `.woff2` files.
  - Active/context/outline color pickers, outline stroke width, dynamic **Album-Art Color Tinting**, and toggleable **Transparent / Frosted Background**.
  - Optional **Taskbar Docking Strip** (`Left` / `Center` / `Right`), foreground **App Blacklist**, and **Per-App Layout Profiles** (event-driven via `SetWinEventHook`).
  - Smooth ease-in-out lyric glide transitions, configurable previous/upcoming line counts (`1–4`) & modes (`Both`, `Upcoming`, `Previous`, `Current Only`), toggleable progress bar (`Line`, `Timer`, `Countdown`, `Top`/`Bottom`), and auto-hide when playback is paused/stopped.

---

## Controls

| Action | Default Control |
| :--- | :--- |
| Toggle **Locked (Click-Through)** / **Edit Mode** | `Ctrl + Shift + L` (configurable) or Left-click System Tray icon |
| Move / Resize Overlay | Drag header or window edges while in **Edit Mode** |
| Open Settings / Switch Lyrics | Click the gear or **Lyrics** button in **Edit Mode**, or right-click System Tray |
| Hide / Show / Quit | System Tray context menu |

> **Gaming Compatibility:** Run games in **Borderless Windowed** or **Windowed** mode. Overlayrical uses standard OS-level `alwaysOnTop` windows and never hooks DirectX/Vulkan, keeping it safe with anti-cheat systems.

---

## Optional: Spotify Web API Setup

Windows SMTC works out of the box with no login. If you prefer the Spotify Web API provider:
1. Create an app in the [Spotify Developer Dashboard](https://developer.spotify.com/dashboard).
2. Add `http://127.0.0.1:43821/callback` under **Redirect URIs**.
3. Open Overlayrical **Settings → Media Provider → Spotify Web API**, paste your **Client ID**, and click **Connect**.

---

## Building from Source

### Prerequisites
- **Node.js** + **pnpm**
- **Rust** (`stable-x86_64-pc-windows-msvc` on Windows)
- **Visual Studio C++ Build Tools** & **WebView2 Runtime** (pre-installed on Windows 10/11)

### Commands
```powershell
# Install frontend dependencies
pnpm install

# Run in development mode
pnpm tauri dev

# Run frontend & Rust unit tests
node --test src/utils/lyricsSync.test.ts src/utils/timeFormat.test.ts src/utils/fonts.test.ts src/utils/profiles.test.ts
cargo test --manifest-path src-tauri/Cargo.toml

# Build Windows portable .exe & NSIS installer
pnpm build:exe
```

Release artifacts are output to:
- `src-tauri/target/release/overlayrical.exe` *(Standalone portable `.exe`)*
- `src-tauri/target/release/bundle/nsis/Overlayrical_<version>_x64-setup.exe` *(Windows installer)*
