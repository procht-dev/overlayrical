# Overlayrical

A lightweight, transparent, always-on-top, click-through desktop lyrics overlay for Windows 10/11 built with **Tauri v2**, **Rust**, and **React**.

---

## What It Does

Overlayrical floats real-time, synced song lyrics directly over your desktop, browser, or Borderless Windowed games without getting in the way.

- **Automatic Media Tracking:** Reads your active player automatically via Windows SMTC (Spotify, YouTube Music, Apple Music, browsers, VLC, and more) with zero login required—plus an optional Spotify Web API provider.
- **Synced Lyrics & Offline Cache:** Fetches synced lyrics from [LRCLIB](https://lrclib.net), caches played tracks locally for offline listening, and includes a built-in Lyrics Picker, custom `.lrc` paste, and per-track timing offsets.
- **Offline Romanization:** Automatically detects and romanizes Japanese, Korean, Chinese, and Cyrillic lyrics locally (`Off`, `Subtitle`, or `Replace`).
- **Customizable Display:** Adjust fonts (built-in, installed Windows fonts, or imported `.ttf`/`.otf`/`.woff2`), colors, album-art tinting, translucent backdrop, 7 smooth GPU lyric transitions, optional progress bar, taskbar docking strip, app blacklist, and per-app layout profiles.

---

## Why It's Useful

- **No Alt-Tabbing:** Keep lyrics readable while gaming, working, or studying—all mouse clicks pass straight through the overlay in Locked mode.
- **Minimal Overhead:** Built on native Rust and WebView2 instead of Electron, idling near 0% CPU when paused or hidden.
- **Anti-Cheat Safe:** Uses standard OS-level always-on-top windows with zero DirectX/Vulkan hooking or DLL injection (run games in **Borderless Windowed** or **Windowed** mode).
- **Works Without an Account:** Plays nicely with your existing desktop music players out of the box, and still displays previously cached lyrics when you're offline.

---

## Getting Started

### 1. Download & Run (Windows 10/11)

1. Download the latest release from the [GitHub Releases](https://github.com/procht-dev/overlayrical/releases) page:
   - **Installer (Recommended):** `Overlayrical_1.0.0_x64-setup.exe`
   - **Portable:** `overlayrical.exe` (no installation required)
2. Launch **Overlayrical** (if Windows SmartScreen prompts on first launch for an unsigned app, click **More info → Run anyway**).
3. Play any song in Spotify, YouTube Music, Apple Music, or another Windows media player—lyrics appear automatically.

### 2. Basic Controls

- **`Ctrl + Shift + L`** *(or left-click the System Tray icon)* — Toggle between **Locked** (click-through) and **Edit Mode**.
- **Move & Resize** — Drag the top bar or edges while in **Edit Mode**.
- **Settings / Apps / Lyrics** — Click the gear or **Lyrics** button in **Edit Mode**, or right-click the **System Tray** icon to open Settings, hide the overlay, or quit.

### 3. Build from Source *(Optional)*

Requires **Node.js**, **pnpm**, **Rust** (`stable-x86_64-pc-windows-msvc`), and **Visual Studio C++ Build Tools**:

```powershell
pnpm install
pnpm tauri dev      # Run locally in dev mode
pnpm build:exe      # Build Windows .exe and NSIS installer
```
