# Overlayrical

A lightweight, transparent, always-on-top, click-through desktop lyrics overlay for Windows 10/11 built with **Tauri v2**, **Rust**, and **React**.

https://github.com/user-attachments/assets/5e0b3634-8fba-4ed2-a7f9-36a7baf460ae

---

## What It Does

Overlayrical floats real-time, synced song lyrics directly over your desktop, browser, or Borderless Windowed games without getting in the way.

- **Automatic Media Tracking:** Reads your active player automatically via Windows SMTC (Spotify, YouTube Music, Apple Music, browsers, VLC, and more) with zero login required.
- **Synced Lyrics & Offline Cache:** Fetches synced lyrics from [LRCLIB](https://lrclib.net), caches played tracks locally for offline listening, and includes a built-in Lyrics Picker, custom `.lrc` paste, and per-track timing offsets.
- **Offline Romanization:** Automatically detects and romanizes Japanese (MeCab/IPADIC), Korean, Chinese, and Cyrillic lyrics locally (`Off`, `Subtitle`, or `Replace`).

<p align="center">
  <img width="480" alt="overlayrical_demo_2" src="https://github.com/user-attachments/assets/462ca3d3-1c45-43fb-9831-84f8ba9a4831" />
</p>

- **Customizable Display:** Adjust fonts (built-in, installed Windows fonts, or imported `.ttf`/`.otf`/`.woff2`), colors, album-art tinting, translucent backdrop (with adjustable opacity, blur, inner padding, and corner radius), 7 smooth GPU lyric transitions, optional Track Info (`Title`, `Artist`, `Album`) and Progress Bar (`Line`, `Timer`, `Countdown`), app blacklist, and per-app layout profiles.

<p align="center">
  <img width="480" alt="overlayrical_demo_1" src="https://github.com/user-attachments/assets/4a27f45b-89f7-4099-9aaf-9b71fb39e62f" />
</p>

---

## Why It's Useful

- **No Alt-Tabbing:** Keep lyrics readable while gaming, working, or studying—all mouse clicks pass straight through the overlay in Locked mode.
- **Minimal Overhead:** Built on native Rust and WebView2 instead of Electron, idling near 0% CPU when paused, hidden, or playing media without lyrics.
- **Anti-Cheat Safe:** Uses standard OS-level always-on-top windows with zero DirectX/Vulkan hooking or DLL injection (run games in **Borderless Windowed** or **Windowed** mode).
- **Works Without an Account:** Connects to your existing desktop music players automatically and still shows previously cached lyrics offline.

---

## Getting Started

### 1. Download & Run (Windows 10/11)

1. Download the latest Windows installer (`Overlayrical_1.0.0_x64-setup.exe`) from the [GitHub Releases](https://github.com/procht-dev/overlayrical/releases) page and run it.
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
pnpm tauri dev          # Run locally in dev mode
pnpm build:installer    # Build Windows NSIS installer
```

---

## Support

Overlayrical is free and open-source with no locked features. If it's useful to you and you'd like to support ongoing updates:

- **[Ko-fi](https://ko-fi.com/prochtdev)**
- **[Patreon](https://www.patreon.com/cw/prochtdev)**

---

## Credits & License

- Synced lyrics are powered by **[LRCLIB](https://lrclib.net)**.
- Licensed under the **[MIT License](LICENSE)** — see **[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)** for embedded open-source software and IPADIC dictionary attributions.
- *Overlayrical is an independent open-source utility and is not affiliated with, endorsed by, or sponsored by Spotify, YouTube, Apple, or LRCLIB.*
