<p align="center">
  <a href="https://wowisland.netlify.app/en/"><img src="docs/en/hero.webp" alt="“Windows has an island.” The black WowIsland pill floating on the sea at dawn." width="100%"></a>
</p>

<p align="center">
  <b>WowIsland replaces the Windows taskbar with glass and puts an island at the top of your screen.</b><br>
  The island changes shape with whatever happens on your PC: a message, a login code, a song, a download, a call.
</p>

<p align="center">
  <a href="https://github.com/Belius303/wowisland/releases/latest/download/WowIsland.exe"><b>Download for Windows</b></a>
  &nbsp;&nbsp;·&nbsp;&nbsp;
  <a href="https://wowisland.netlify.app/en/">Website</a>
  &nbsp;&nbsp;·&nbsp;&nbsp;
  <a href="https://github.com/Belius303/wowisland/releases">What's new</a>
  &nbsp;&nbsp;·&nbsp;&nbsp;
  <a href="README.fr.md">Français</a>
</p>

<p align="center">
  <sub>Free and open source · Windows 10 and 11 · a single 12 MB file, no installer · English, French and Polish</sub>
</p>

<br>

<p align="center">
  <a href="https://wowisland.netlify.app/wowisland.mp4"><img src="docs/wowisland.webp" alt="A day on the island, from dawn to dawn: notifications, login codes, the glass bar, the panels, music, downloads, Discord and games." width="100%"></a>
</p>

<p align="center">
  <sub>One day on the island, in half a minute. <a href="https://wowisland.netlify.app/wowisland.mp4">Watch it full size</a>, or <a href="https://wowisland.netlify.app/en/">scroll through it yourself</a>.</sub>
</p>

<br>

## A day on the island

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/en/notifications.webp" alt="A WhatsApp message coming down from the island" width="100%">
      <p>Notifications from Windows and your iPhone come down from the island, then leave on their own. The rest of the screen stays still.</p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/en/codes.webp" alt="A login code shown by the island, already copied" width="100%">
      <p>A login email reaches Gmail: the island reads the code, copies it and shows it to you. All that is left is to paste.</p>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/en/bar.webp" alt="The glass bar, enlarged, above a turquoise lagoon" width="100%">
      <p>Your apps, the weather, the time: the bar takes the place of the Windows one, and the wallpaper bends underneath.</p>
    </td>
    <td valign="top">
      <img src="docs/en/tools.webp" alt="Start, quick settings, weather, calendar and AI limits, each on its own island" width="100%">
      <p>Start and search, quick settings, calendar, clipboard history, screenshots, window previews, AI limits: every panel comes from the same glass.</p>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/en/music.webp" alt="The open island with a song, its lyrics, a live stream and a video" width="100%">
      <p>The cover gives the island its tint and the lyrics scroll in time. A stream, a video and an album at once? It follows them all, music first.</p>
    </td>
    <td valign="top">
      <img src="docs/en/downloads.webp" alt="A download ring filling up above the sea at night" width="100%">
      <p>Copy a YouTube, TikTok, X or Reddit address and the island offers the rest. The ring fills up, the file is there, and it can go to your phone.</p>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/en/voice.webp" alt="Four anime portraits in smoked glass, floating on the sea at night: a Discord voice channel" width="100%">
      <p>Who comes in, who is talking, your mic: the Discord channel fits in the island. Mute or leave right from there.</p>
    </td>
    <td valign="top">
      <img src="docs/en/game.webp" alt="The island asleep on the sea during a game" width="100%">
      <p>With a game in full screen, the island no longer opens under the mouse. In League of Legends, it just slips in the next item to buy.</p>
    </td>
  </tr>
</table>

## Install

1. **[Download WowIsland.exe](https://github.com/Belius303/wowisland/releases/latest/download/WowIsland.exe)** and run it. There is nothing to install.
2. Right-click the bar and choose **Settings** to make it yours.
3. Link Gmail, Spotify or Discord in **Settings → Accounts**, only if you want what they bring.

**Windows shows a warning?** The program isn't signed yet. Click *More info*, then *Run anyway*. You can check the file first against the SHA-256 published with each version: `certutil -hashfile WowIsland.exe SHA256`.

**You want the Windows taskbar back?** Quit WowIsland and it returns at once. To keep both, turn off **Settings → General → Replace the taskbar**, or start with `WowIsland.exe --try` to have a look without changing anything.

**Updates** are offered by the island itself, and checked before they are installed.

## Private by design

No account, no analytics, no server. Your settings stay on your PC in a single folder, `%USERPROFILE%\.dynamicisland`, and your passwords are encrypted by Windows. WowIsland only talks to a service when you use the feature that needs it: the full list is in **[PRIVACY.md](PRIVACY.md)**.

## Everything it does

<details>
<summary><b>The bar and its panels</b></summary>
<br>

- **Bar**: liquid glass, frosted, transparent, dark or light; one pill or separate islands; auto-hide; several screens; the apps you pinned in Windows, kept in sync.
- **Start and search**: apps, files, calculations and the web from the Windows key.
- **Windows**: live previews and an Alt+Tab switcher.
- **Clipboard**: history with images, on Win+V.
- **Quick settings**: Wi-Fi, Bluetooth, volume of each app, microphone, brightness, power mode, dark and light theme, and Mullvad VPN with its countries.
- **Screenshots**: a region or the whole screen, with text recognition (OCR) and QR codes read on your PC.
- **At a glance**: weather, calendar, world clocks, disk, memory, processor temperature, screen time, GitHub contributions, AI limits, wallpapers, trash.

</details>

<details>
<summary><b>The island</b></summary>
<br>

- **Music**: Spotify, your browser, the built-in player and any app that reports to Windows. Songs, videos and live streams are told apart, and synced lyrics come from [LRCLIB](https://lrclib.net).
- **Codes and mail**: Gmail in real time, codes copied for you, login links one click away.
- **Notifications**: from Windows, and from your iPhone through Phone Link.
- **Downloads**: YouTube, TikTok, X and Reddit through [yt-dlp](https://github.com/yt-dlp/yt-dlp) and ffmpeg, plus the ones from your browser.
- **Send to phone**: drop a file on the island and it leaves over Wi-Fi with [LocalSend](https://localsend.org).
- **Discord**: who is there, who is talking, mute, deafen, leave.
- **Claude Code**: a small chat, and what is left of your limits.
- **League of Legends**: champion select, runes, builds from OP.GG and Riot's Data Dragon, objective timers, advice for the five roles.
- **iPhone**: battery, plugged in or over Bluetooth.

</details>

<details>
<summary><b>How it is built</b></summary>
<br>

One native Rust program: Direct2D and `Windows.UI.Composition`, no browser inside. If WowIsland stops or freezes, a second process puts the Windows taskbar back.

```
crates/
  motion/     springs (from Smooth, MIT/Apache-2.0)
  shapes/     rounded geometry (from Smooth, MIT/Apache-2.0)
  compose/    Direct2D/WARP and Windows.UI.Composition renderer (from Smooth, MIT/Apache-2.0)
  core/       settings, languages, layout, search, clipboard, feeds, usage (GPL-3.0)
  platform/   Windows integration: taskbar, audio, network, power, tray, pins (GPL-3.0)
  wow/        what the island knows: Gmail, codes, League, Claude, LocalSend, OCR, Mullvad, iPhone (GPL-3.0)
  shell/      everything you see: the bar, the island, the panels (GPL-3.0)
```

</details>

<details>
<summary><b>Build it yourself</b></summary>
<br>

```bash
cargo test --workspace
cargo build --release --bin wowisland
```

The program is `target\release\wowisland.exe`. It can also draw any of its views to a picture, without touching the screen:

```bash
target\release\wowisland.exe --render top-music out.png
target\release\wowisland.exe --render bar bar.png fr
```

`WOWISLAND_HOME` moves the settings folder somewhere else.

</details>

## Credits

Made by [Belius303](https://github.com/Belius303), with the help of AI.

The native engine, its springs and the bar come from **[Smooth](https://github.com/fursonek/smooth)** by fursonek. See [NOTICE.md](NOTICE.md).

WowIsland is under the **[GPL-3.0](LICENSE)** license; `motion`, `shapes` and `compose` stay under MIT / Apache-2.0. The first generation, built with Tauri, is kept under the tag [`v0.2.1`](https://github.com/Belius303/wowisland/tree/v0.2.1).
