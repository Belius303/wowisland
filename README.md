<p align="center">
  <img src="docs/banner-en.png" alt="WowIsland — Native Rust Windows 11 shell & Dynamic Island" width="100%">
</p>

<p align="center">
  <a href="https://github.com/Belius303/wowisland/releases/latest"><img src="https://img.shields.io/github/v/release/Belius303/wowisland?style=flat-square&color=9b4dff&label=release" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-4f7cff?style=flat-square&logo=windows11&logoColor=white" alt="Windows 10 | 11">
  <img src="https://img.shields.io/badge/100%25%20Native-Rust%20%2B%20Direct2D-ff5c8a?style=flat-square&logo=rust&logoColor=white" alt="100% Native Rust + Direct2D">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-4fd8c9?style=flat-square" alt="GPL-3.0 license"></a>
  <a href="https://wowisland.netlify.app"><img src="https://img.shields.io/badge/website-wowisland.netlify.app-30d158?style=flat-square" alt="Website"></a>
</p>

<p align="center">
  <b>English</b> · <a href="README.fr.md">Français</a>
</p>

<p align="center">
  <a href="https://github.com/Belius303/wowisland/releases/latest/download/WowIsland.exe"><b>⬇️ Download WowIsland.exe</b></a>
  &nbsp;·&nbsp; single native exe, zero WebView2, zero Tauri
</p>

---

**WowIsland 2.0** combines a **100% native Rust Windows 11 shell** (powered by [Smooth](https://github.com/fursonek/smooth)'s Direct2D / WARP + `Windows.UI.Composition` engine) with WowIsland's top-center **Dynamic Island**.

- **Zero WebView2, zero Tauri, zero browser runtime** — instant startup, crisp GPU glass compositing, zero idle cursor polling (`SetWindowRgn` + `Windows.UI.Composition`).
- **Dual surfaces on a single native engine**:
  - **Bottom (configurable):** Smooth's full Windows 11 shell — floating glass islands, pill/Home, Start & instant search, live Alt+Tab switcher, Win+V clipboard with images, screenshot preview & drag, Quick Settings, weather, AI limits, GitHub contributions, screen time, wallpaper picker, tray icon pinning, auto-hide (`Never` / `Covered` / `Always`), multi-monitor, double-fork `--guard`/`--watch` + anti-freeze watchdog (`pulse_thread`) to always restore the Windows taskbar.
  - **Top-center (primary monitor):** WowIsland's morphing Dynamic Island with a live priority queue and 7 tabs (`Music`, `Alerts`, `Tools`, `Discord`, `Claude`, `Games`, `Devices`).
- **Interfaces in English, French, and Polish.**

## Everything it does

| | |
|---|---|
| 🪟 **Windows 11 Shell** | Replaces or runs beside the taskbar (`--try`), live pins synced from Windows, auto-hide, `Never`/`Covered`/`Always`, multi-monitor, Alt+Tab switcher, Win+V clipboard |
| 🎵 **Music & Lyrics** | GSMTC media controls, several players followed at once (Spotify, browser, built-in player…), songs, videos and live streams told apart, album-art colors, synced karaoke lyrics ([LRCLIB](https://lrclib.net)), Spotify Web API (PKCE), built-in local music player |
| 🔑 **Gmail & OTP** | Real-time push (IMAP IDLE), DPAPI-encrypted passwords, auto-copied 2FA codes, magic links, optional chime & island-only notifications |
| 🛡️ **Quick Settings & VPN** | Wi-Fi, Bluetooth, audio mixer, microphone mute, brightness, power modes, dark/light theme toggle, **Mullvad VPN** country selector |
| 📸 **Capture & OCR** | Region/full screenshots, local WinRT OCR & `rqrr` QR decoder right from screenshot previews |
| ⬇️ **Downloads & LocalSend** | YouTube/TikTok/X/Reddit downloader (`yt-dlp` / `ffmpeg`), browser download watcher, built-in **LocalSend v2** sender (drag & drop onto the Top Island) |
| 🎧 **Discord Voice** | Channel members, speaking indicator, mute/deafen/leave via Discord local RPC |
| 🤖 **Claude Code & Quotas** | Mini Claude Code chat session + multi-account quota tracking surfaced in both the Top Island and the bottom AI limits island |
| ⚔️ **Games & LoL Coach** | Game detection + hover click-through lock, LCU Champ Select, auto-runes, OP.GG + Data Dragon contextual builds, 5-role macro coach, objective timers |
| 🔋 **iPhone USB & Extras** | USB battery (`idevice`/usbmuxd), CPU temperature, world clocks, day/month progress, trash & show-desktop islands |
| 🔄 **Updates & Safety** | Built-in GitHub release updater with SHA-256 verification, `panic = "unwind"` taskbar restoration, double-fork `--guard` + 8s UI freeze watchdog |

## Get started

1. **[Download WowIsland.exe](https://github.com/Belius303/wowisland/releases/latest/download/WowIsland.exe)** and run it (use `--try` to test beside the Windows taskbar first).
2. Open **Settings** from the Quick Settings gear icon or right-click any bar island.
3. Configure accounts (Gmail, Spotify, Discord, Claude Code) under *Settings → Accounts* and Top Island behavior under *Settings → Top Island*.

All data lives in `%USERPROFILE%\.dynamicisland` (no MSIX AppData redirection). Override with `WOWISLAND_HOME` or `SMOOTH_HOME`.

> **SmartScreen warning?** The exe isn't code-signed yet: click *More info → Run anyway*, verify the published SHA-256 (`certutil -hashfile WowIsland.exe SHA256`), or build from source.

## Build from source

```bash
cargo test --workspace
cargo build --release --bin wowisland
```

The release binary is `target\release\wowisland.exe`.

Headless visual renderer (no screen touched):

```bash
target\release\wowisland.exe --render top-lol out.png fr
target\release\wowisland.exe --render bar bar.png fr
```

Supported views include `bar`, `home`, `quick`, `mullvad`, `top-island`, `top-music`, `top-alerts`, `top-tools`, `top-discord`, `top-claude`, `top-lol`, `top-devices`, `settings-topisland`, `settings-accounts`, and more.

## Architecture

```
crates/
  motion/     spring physics engine (from fursonek/smooth, MIT/Apache-2.0)
  shapes/     rounded geometry primitives (from fursonek/smooth, MIT/Apache-2.0)
  compose/    Direct2D/WARP + Windows.UI.Composition renderer (from fursonek/smooth, MIT/Apache-2.0)
  core/       config, i18n (EN/FR/PL), layout, search, stash, feeds, usage (GPL-3.0)
  platform/   Win32 shell integration, taskbar, audio, net, power, tray, pins (GPL-3.0)
  wow/        pure-Rust WowIsland backend (Gmail, OTP, LoL, Claude, LocalSend, OCR, Mullvad, iPhone…)
  shell/      unified native UI (bottom bar + top Dynamic Island, Overlay, UIA, --render, --guard)
```

## Privacy

Everything stays locally on your PC in `%USERPROFILE%\.dynamicisland`. Secrets are encrypted with Windows **DPAPI**. See **[PRIVACY.md](PRIVACY.md)** for the full list of optional external services.

## Credits

- Built by [Belius303](https://github.com/Belius303), with the help of AI.
- Native rendering engine, motion physics, and Windows 11 shell architecture adapted from **[fursonek/smooth](https://github.com/fursonek/smooth)**. See [NOTICE.md](NOTICE.md).

## License

- Combined application (`WowIsland.exe`) and `crates/{core,platform,wow,shell}`: **[GPL-3.0-only](LICENSE)**.
- `crates/{motion,shapes,compose}`: MIT / Apache-2.0 (see [NOTICE.md](NOTICE.md)).
- The previous Tauri v0.2.1 implementation is preserved under git tag `v0.2.1`.
