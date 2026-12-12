# Third-Party Notices & Attributions

Overlayrical incorporates open-source libraries, morphological dictionary data, and public community services. Full gratitude to the maintainers and contributors of the following projects.

---

## Lyrics Data Service

- **LRCLIB** — <https://lrclib.net>  
  Overlayrical queries the public LRCLIB API on demand to fetch community-contributed synced and plain lyrics. Lyrics remain the intellectual property of their respective copyright holders. Overlayrical is an independent project and is not affiliated with or endorsed by LRCLIB.

---

## Embedded Japanese Morphological Dictionary (IPADIC)

Overlayrical embeds the **IPADIC** dictionary via `lindera-ipadic` for offline Japanese lyric romanization:

- **Project:** MeCab IPADIC / `lindera-ipadic`
- **Upstream:** <https://github.com/lindera/lindera> and <https://taku910.github.io/mecab/>
- **Copyright Holders:**
  - Nara Institute of Science and Technology (NAIST), 2000–2003
  - Information-technology Promotion Agency (IPA) / Institute for New Generation Computer Technology (ICOT), 1996–2000
- **License:** IPADIC Permissive License (permits free use, copying, modification, and redistribution for commercial and non-commercial purposes provided this attribution and disclaimer of warranty are retained; provided "as is" without express or implied warranty).

---

## Core Rust Dependencies

| Crate | Purpose | License |
| :--- | :--- | :--- |
| `tauri` / `tauri-plugin-global-shortcut` / `tauri-plugin-store` / `tauri-plugin-opener` | Desktop runtime, tray, shortcuts, persistence, browser links | MIT OR Apache-2.0 |
| `windows` (`windows-rs`) | Windows SMTC, DirectWrite font enumeration, WinEventHook | MIT OR Apache-2.0 |
| `tokio` | Async runtime | MIT |
| `reqwest` | HTTPS client for LRCLIB (`rustls-tls`) | MIT OR Apache-2.0 |
| `serde` / `serde_json` | Serialization | MIT OR Apache-2.0 |
| `image` | Album-art accent color decoding | MIT OR Apache-2.0 |
| `lindera` (`embed-ipadic`) | Offline Japanese morphological segmentation | MIT |
| `wana_kana` | Kana-to-Romaji conversion | MIT |
| `pinyin` | Offline Chinese Pinyin conversion | MIT |

---

## Core Frontend Dependencies

| Package | Purpose | License |
| :--- | :--- | :--- |
| `react` / `react-dom` | UI rendering | MIT |
| `@tauri-apps/api` / `@tauri-apps/plugin-store` / `@tauri-apps/plugin-global-shortcut` | Tauri frontend IPC bindings | MIT OR Apache-2.0 |
| `lucide-react` | Vector icons | ISC |
| `tailwindcss` / `vite` / `typescript` | Styling, bundler, and type checker | MIT / Apache-2.0 |
