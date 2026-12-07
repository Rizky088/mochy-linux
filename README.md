# Mochy Linux (Mochy Music Ext for Linux ARM64)

> **Unofficial Native Linux Port** — Built in **Rust + Tauri v2** as a Linux `aarch64` (and `x86_64`) companion to [**Mochy Music Ext**](https://github.com/Rizky088/Mochy-Music-Ext), forked from [**Mochy Music**](https://github.com/realidkroo/mochy-music) by **realidkroo** (Roo), **Keycii** (key), and upstream contributors. Free and open source under **GPL-3.0**.

Designed for native Wayland / Hyprland on **Arch Linux ARM** (such as the Xiaomi Pad 6S Pro `arch-sheng`) and desktop Linux, bringing Mochy Ext's sleek translucent wallpaper-matched UI, multi-source streaming, synced lyrics, and library features to Linux without Android container overhead.

---

## Features

- **Multi-Source Streaming:**
  - **YouTube Music** (native InnerTube `WEB_REMIX` search + `yt-dlp` stream extraction)
  - **Monochrome Music** (lossless FLAC stream lookup)
  - **SoundCloud** (search & playback)
- **Native Linux Audio & Desktop Integration:**
  - **`mpv` JSON IPC backend** for gapless PipeWire/ALSA playback, FLAC/Opus/HLS/DASH support, and hardware-friendly buffering.
  - **MPRIS2 D-Bus (`org.mpris.MediaPlayer2.mochy`)** so Hyprland media keys (`playerctl`), lock screens (`hyprlock`), and Waybar work natively.
- **Mochy Ext Visuals:**
  - **Wallpaper-matched translucent glass UI** with automatic dominant palette extraction from your wallpaper or current album art.
  - **Live video wallpaper** background support and toggles for cover glow / bottom fade.
  - **1:1 (Square) and 3:4 (Tall) animated album art** with per-song custom cover pickers (MP4, WebM, GIF, WebP).
- **Synced Lyrics:**
  - Multi-provider synced LRC lyrics via **LRCLIB** with **Better Lyrics** fallback, tap-to-seek, and per-track millisecond offset adjustment.
- **Local Library & Safe Downloads:**
  - Local SQLite database (`~/.local/share/mochy-linux/mochy.db`) for Liked songs, Playlists, Play History, **Hidden / "Don't recommend" songs**, and Offline Downloads (cancelling active downloads preserves completed tracks).
- **Mochy Ext Module Store & Custom Modules:**
  - Browse and one-click install directly from the live **Mochy Ext Module Store** (`mochy-ext-store.prabandaririzky.workers.dev`).
  - Native **Mochy WebModule** HTTP protocol support (`/manifest.json`, `/search`, `/stream/{id}`, `/lyrics`) for link-based source & lyrics providers (e.g. `https://nct.s1ncx.site`).
  - Automatic extraction of Mochy Store `.zip` theme/look packs (accent/pure-black palette, blur strength, corner radius, bundled `.ttf`/`.otf` fonts, and wallpapers); Android `.apk`/DEX code modules are cleanly flagged as `Android DEX`.
  - Also supports declarative custom `.json` theme & source modules via link or local import (see `examples/modules/`).
- **Scrobbling:**
  - **Last.fm** (with custom API key & shared secret) and **ListenBrainz** now-playing & scrobble support.

---

## Installing on Arch Linux ARM (`arch-sheng`)

### Runtime Dependencies
```bash
sudo pacman -S --needed webkit2gtk-4.1 gtk3 mpv yt-dlp sqlite dbus openssl
```

### Build & Install via `PKGBUILD`
```bash
makepkg -si
```

### Development Mode
```bash
# Install Node.js & Rust toolchain if needed
sudo pacman -S --needed rust nodejs npm

npm install
npm run tauri dev
```

### Production Build
```bash
npm install
npm run tauri build
```

---

## License & Credits

Mochy Linux is licensed under the **GNU General Public License v3.0** ([LICENSE](LICENSE)), completely free and ad-free. See [CREDITS.md](CREDITS.md) for full attribution.

<!-- mochy-credit:start · f208ad37 -->
## Upstream & Inspiration

Started life as a native Linux Rust port inspired by [**Mochy Music**](https://github.com/realidkroo/mochy-music) and [**Mochy Music Ext**](https://github.com/Rizky088/Mochy-Music-Ext).

- **Mochy Music** by [realidkroo](https://github.com/realidkroo/mochy-music), Keycii, and contributors
- **ViviMusic** by [vivizzz007Z](https://github.com/vivizzz007/vivi-music)
- **Metrolist** by [Mostafa Alagamy](https://github.com/mostafaalagamy/Metrolist)
- **SimpMusic** by [maxrave-dev](https://github.com/maxrave-dev/SimpMusic)
- **ArchiveTune** by [Rukamori](https://github.com/rukamori/ArchiveTune)
- **LRCLIB** by [tranxuanthang](https://github.com/tranxuanthang/lrclib) ([lrclib.net](https://lrclib.net/))
- **Better Lyrics API** by [Boidushya](https://github.com/better-lyrics/api)
- **Monochrome Music** ([monochrome.st](https://monochrome.st))
<!-- mochy-credit:end -->
