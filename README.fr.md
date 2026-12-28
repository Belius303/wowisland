<p align="center">
  <img src="docs/banner-fr.png" alt="WowIsland — Shell Windows 11 et Dynamic Island en Rust natif" width="100%">
</p>

<p align="center">
  <a href="https://github.com/Belius303/wowisland/releases/latest"><img src="https://img.shields.io/github/v/release/Belius303/wowisland?style=flat-square&color=9b4dff&label=version" alt="Dernière version"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-4f7cff?style=flat-square&logo=windows11&logoColor=white" alt="Windows 10 | 11">
  <img src="https://img.shields.io/badge/100%25%20Natif-Rust%20%2B%20Direct2D-ff5c8a?style=flat-square&logo=rust&logoColor=white" alt="100% Natif Rust + Direct2D">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0-4fd8c9?style=flat-square" alt="Licence GPL-3.0"></a>
  <a href="https://wowisland.netlify.app"><img src="https://img.shields.io/badge/site-wowisland.netlify.app-30d158?style=flat-square" alt="Site web"></a>
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Français</b>
</p>

<p align="center">
  <a href="https://github.com/Belius303/wowisland/releases/latest/download/WowIsland.exe"><b>⬇️ Télécharger WowIsland.exe</b></a>
  &nbsp;·&nbsp; un seul exécutable natif, sans WebView2, sans Tauri
</p>

---

**WowIsland 2.0** fusionne un **shell Windows 11 100 % Rust natif** (moteur Direct2D / WARP + `Windows.UI.Composition` issu de [Smooth](https://github.com/fursonek/smooth)) avec la **Dynamic Island** en haut de l'écran de WowIsland.

- **Zéro WebView2, zéro Tauri, zéro navigateur embarqué** — démarrage instantané, verre dépoli GPU fluide, zéro polling du curseur (`SetWindowRgn` + `Windows.UI.Composition`).
- **Deux surfaces natives unifiées sur le même moteur** :
  - **En bas (configurable) :** le shell complet de Smooth — îles flottantes en verre, pilule/Accueil, Démarrer et recherche instantanée, Alt+Tab en direct, presse-papiers Win+V avec images, aperçu capture + glisser-déposer, Réglages rapides, météo, quotas IA, GitHub, temps d'écran, fond d'écran, icônes épinglées de la zone de notification, masquage auto (`Never` / `Covered` / `Always`), multi-écran, double-fork `--guard`/`--watch` et watchdog anti-freeze (`pulse_thread`).
  - **En haut au centre (écran principal) :** la Dynamic Island de WowIsland avec file de priorité compacte et 7 onglets (`Musique`, `Alertes`, `Outils`, `Discord`, `Claude`, `Jeux`, `Appareils`).
- **Interface en français, anglais et polonais.**

## Toutes les fonctionnalités

| | |
|---|---|
| 🪟 **Shell Windows 11** | Remplace ou accompagne la barre Windows (`--try`), sync des épingles Windows en direct, masquage auto, multi-écran, Alt+Tab et presse-papiers Win+V |
| 🎵 **Musique et paroles** | Contrôles GSMTC, plusieurs lectures suivies en même temps (Spotify, navigateur, lecteur intégré…), musiques, vidéos et lives distingués, couleurs de pochette, paroles karaoké synchronisées ([LRCLIB](https://lrclib.net)), Spotify Web API (PKCE), lecteur local intégré |
| 🔑 **Gmail et OTP** | Push temps réel (IMAP IDLE), mots de passe chiffrés DPAPI, codes 2FA copiés automatiquement, liens magiques, carillon et mode « île seule » |
| 🛡️ **Réglages rapides & VPN** | Wi-Fi, Bluetooth, mélangeur audio, micro muet, luminosité, énergie, thème sombre/clair, sélecteur **Mullvad VPN** |
| 📸 **Captures & OCR** | Captures zone/plein écran, OCR local WinRT et décodeur QR `rqrr` directement depuis l'aperçu |
| ⬇️ **Téléchargements & LocalSend** | Téléchargeur YouTube/TikTok/X/Reddit (`yt-dlp` / `ffmpeg`), suivi téléchargements navigateur, envoi **LocalSend v2** intégré (glisser-déposer sur l'île du haut) |
| 🎧 **Vocal Discord** | Membres du salon, indicateur de parole, micro/casque/quitter via le RPC local Discord |
| 🤖 **Claude Code & Quotas** | Mini-session Claude Code + suivi multi-comptes affiché dans l'île du haut et dans l'île IA en bas |
| ⚔️ **Jeux & Coach LoL** | Détection de jeu + verrouillage de survol en plein écran/borderless, Champ Select LCU, auto-runes, builds OP.GG + Data Dragon, coach macro 5 rôles et timers |
| 🔋 **iPhone USB & Extras** | Batterie USB (`idevice`/usbmuxd), température CPU, horloges mondiales, progression jour/mois, corbeille et bureau |
| 🔄 **Mises à jour & Sécurité** | Mise à jour GitHub avec vérification SHA-256, `panic = "unwind"` pour restaurer la barre Windows, double-fork `--guard` + watchdog 8s |

## Démarrer

1. **[Télécharge WowIsland.exe](https://github.com/Belius303/wowisland/releases/latest/download/WowIsland.exe)** et lance-le (utilise `--try` pour tester à côté de la barre Windows).
2. Ouvre les **Réglages** depuis l'icône engrenage des Réglages rapides ou clic droit sur une île.
3. Configure tes comptes (Gmail, Spotify, Discord, Claude Code) dans *Réglages → Comptes* et l'île du haut dans *Réglages → Île du haut*.

Toutes les données restent dans `%USERPROFILE%\.dynamicisland` (sans redirection MSIX AppData). Variable de surcharge : `WOWISLAND_HOME` ou `SMOOTH_HOME`.

## Compiler depuis les sources

```bash
cargo test --workspace
cargo build --release --bin wowisland
```

L'exécutable généré est `target\release\wowisland.exe`.

Rendu visuel hors écran (sans toucher à l'écran) :

```bash
target\release\wowisland.exe --render top-lol out.png fr
target\release\wowisland.exe --render bar bar.png fr
```

## Architecture

```
crates/
  motion/     moteur de ressorts (issu de fursonek/smooth, MIT/Apache-2.0)
  shapes/     géométrie arrondie (issu de fursonek/smooth, MIT/Apache-2.0)
  compose/    rendu Direct2D/WARP + Windows.UI.Composition (issu de fursonek/smooth, MIT/Apache-2.0)
  core/       config, i18n (EN/FR/PL), layout, recherche, presse-papiers, flux, quotas (GPL-3.0)
  platform/   intégration Win32, barre des tâches, audio, réseau, énergie, tray, épingles (GPL-3.0)
  wow/        backend pur Rust WowIsland (Gmail, OTP, LoL, Claude, LocalSend, OCR, Mullvad, iPhone…)
  shell/      UI native unifiée (barre du bas + Dynamic Island en haut, Overlay, UIA, --render, --guard)
```

## Crédits

- Développé par [Belius303](https://github.com/Belius303), avec l'aide de l'IA.
- Moteur de rendu natif, physique d'animation et architecture du shell Windows 11 adaptés de **[fursonek/smooth](https://github.com/fursonek/smooth)**. Voir [NOTICE.md](NOTICE.md).

## Licence

- Application combinée (`WowIsland.exe`) et `crates/{core,platform,wow,shell}` : **[GPL-3.0-only](LICENSE)**.
- `crates/{motion,shapes,compose}` : MIT / Apache-2.0 (voir [NOTICE.md](NOTICE.md)).
- L'ancienne version Tauri v0.2.1 est conservée sous le tag git `v0.2.1`.
