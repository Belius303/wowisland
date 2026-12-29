<p align="center">
  <a href="https://wowisland.netlify.app"><img src="docs/fr/hero.webp" alt="« Windows a une île. » La pilule noire de WowIsland flotte sur la mer, à l'aube." width="100%"></a>
</p>

<p align="center">
  <b>WowIsland remplace la barre des tâches par du verre et pose une île en haut de ton écran.</b><br>
  L'île change de forme selon ce qui se passe sur ton PC : un message, un code, une musique, un téléchargement, un appel.
</p>

<p align="center">
  <a href="https://github.com/Belius303/wowisland/releases/latest/download/WowIsland.exe"><b>Télécharger pour Windows</b></a>
  &nbsp;&nbsp;·&nbsp;&nbsp;
  <a href="https://wowisland.netlify.app">Le site</a>
  &nbsp;&nbsp;·&nbsp;&nbsp;
  <a href="https://github.com/Belius303/wowisland/releases">Nouveautés</a>
  &nbsp;&nbsp;·&nbsp;&nbsp;
  <a href="README.md">English</a>
</p>

<p align="center">
  <sub>Gratuit et open source · Windows 10 et 11 · un seul fichier de 12 Mo, rien à installer · en français, anglais et polonais</sub>
</p>

<br>

<p align="center">
  <a href="https://wowisland.netlify.app/wowisland.mp4"><img src="docs/wowisland.webp" alt="Une journée sur l'île, de l'aube à l'aube : notifications, codes, barre en verre, panneaux, musique, téléchargements, Discord et jeux." width="100%"></a>
</p>

<p align="center">
  <sub>Une journée sur l'île, en une demi-minute. <a href="https://wowisland.netlify.app/wowisland.mp4">Regarde-la en grand</a>, ou <a href="https://wowisland.netlify.app">parcours-la toi-même</a>.</sub>
</p>

<br>

## Une journée sur l'île

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/fr/notifications.webp" alt="Un message WhatsApp descend de l'île" width="100%">
      <p>Les notifications de Windows et de ton iPhone descendent de l'île, puis repartent toutes seules. Le reste de l'écran ne bouge pas.</p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/fr/codes.webp" alt="L'île montre un code de connexion, déjà copié" width="100%">
      <p>Un mail de connexion arrive dans Gmail : l'île lit le code, le copie et te le montre. Tu n'as plus qu'à coller.</p>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/fr/bar.webp" alt="La barre en verre, agrandie, au-dessus d'un lagon turquoise" width="100%">
      <p>Tes applis, la météo, l'heure : la barre prend la place de celle de Windows, et le fond d'écran se plie dessous.</p>
    </td>
    <td valign="top">
      <img src="docs/fr/tools.webp" alt="Démarrer, réglages rapides, météo, agenda et limites IA, chacun sur son île" width="100%">
      <p>Démarrer et recherche, réglages rapides, agenda, presse-papiers, captures, aperçus de fenêtres, limites IA : tous les panneaux sortent du même verre.</p>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/fr/music.webp" alt="L'île ouverte avec une chanson, ses paroles, un live et une vidéo" width="100%">
      <p>La pochette donne sa teinte à l'île et les paroles défilent en rythme. Un live, une vidéo et un album en même temps ? Elle les suit tous, la musique devant.</p>
    </td>
    <td valign="top">
      <img src="docs/fr/downloads.webp" alt="Un anneau de téléchargement se remplit au-dessus de la mer, la nuit" width="100%">
      <p>Copie une adresse YouTube, TikTok, X ou Reddit, l'île propose la suite. L'anneau se remplit, le fichier est là, et il peut partir sur ton téléphone.</p>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/fr/voice.webp" alt="Quatre portraits d'anime dans du verre fumé, posés sur la mer la nuit : un salon vocal Discord" width="100%">
      <p>Qui entre, qui parle, ton micro : le salon Discord tient dans l'île. Coupe le son ou quitte sans rouvrir la fenêtre.</p>
    </td>
    <td valign="top">
      <img src="docs/fr/game.webp" alt="L'île endormie sur la mer pendant une partie" width="100%">
      <p>Un jeu en plein écran : l'île ne s'ouvre plus au passage de la souris. Sur League of Legends, elle glisse juste le prochain objet à acheter.</p>
    </td>
  </tr>
</table>

## Installer

1. **[Télécharge WowIsland.exe](https://github.com/Belius303/wowisland/releases/latest/download/WowIsland.exe)** et lance-le. Il n'y a rien à installer.
2. Fais un clic droit sur la barre et choisis **Paramètres** pour la mettre à ton goût.
3. Relie Gmail, Spotify ou Discord dans **Paramètres → Comptes**, seulement si tu veux ce qu'ils apportent.

**Windows affiche un avertissement ?** Le programme n'est pas encore signé. Clique sur *Informations complémentaires*, puis *Exécuter quand même*. Tu peux d'abord vérifier le fichier avec le SHA-256 publié avec chaque version : `certutil -hashfile WowIsland.exe SHA256`.

**Tu veux retrouver la barre de Windows ?** Quitte WowIsland, elle revient aussitôt. Pour garder les deux, coupe **Paramètres → Général → Remplacer la barre des tâches**, ou lance `WowIsland.exe --try` pour essayer sans rien changer.

**Les mises à jour** sont proposées par l'île elle-même, et vérifiées avant d'être installées.

## Tes affaires restent chez toi

Pas de compte, pas de statistiques, pas de serveur. Tes réglages restent sur ton PC dans un seul dossier, `%USERPROFILE%\.dynamicisland`, et tes mots de passe sont chiffrés par Windows. WowIsland ne contacte un service que si tu utilises la fonction qui en a besoin : la liste complète est dans **[PRIVACY.md](PRIVACY.md#politique-de-confidentialité)**.

## Tout ce qu'il fait

<details>
<summary><b>La barre et ses panneaux</b></summary>
<br>

- **Barre** : verre liquide, dépoli, transparent, sombre ou clair ; une seule pilule ou des îles séparées ; masquage automatique ; plusieurs écrans ; les applis épinglées dans Windows, toujours à jour.
- **Démarrer et recherche** : applis, fichiers, calculs et web depuis la touche Windows.
- **Fenêtres** : aperçus en direct et Alt+Tab.
- **Presse-papiers** : l'historique avec les images, sur Win+V.
- **Réglages rapides** : Wi-Fi, Bluetooth, volume de chaque appli, micro, luminosité, mode d'alimentation, thème sombre ou clair, et Mullvad VPN avec ses pays.
- **Captures** : une zone ou tout l'écran, avec lecture du texte (OCR) et des QR codes sur ton PC.
- **D'un coup d'œil** : météo, agenda, horloges du monde, disque, mémoire, température du processeur, temps d'écran, contributions GitHub, limites IA, fonds d'écran, corbeille.

</details>

<details>
<summary><b>L'île</b></summary>
<br>

- **Musique** : Spotify, ton navigateur, le lecteur intégré et toute appli qui se déclare à Windows. Musiques, vidéos et lives sont distingués, et les paroles synchronisées viennent de [LRCLIB](https://lrclib.net).
- **Codes et mails** : Gmail en temps réel, codes copiés pour toi, liens de connexion à un clic.
- **Notifications** : celles de Windows, et celles de ton iPhone grâce à Mobile connecté.
- **Téléchargements** : YouTube, TikTok, X et Reddit avec [yt-dlp](https://github.com/yt-dlp/yt-dlp) et ffmpeg, plus ceux de ton navigateur.
- **Envoi au téléphone** : dépose un fichier sur l'île, il part en Wi-Fi avec [LocalSend](https://localsend.org).
- **Discord** : qui est là, qui parle, couper le micro ou le casque, quitter.
- **Claude Code** : une petite discussion, et ce qu'il reste de tes limites.
- **League of Legends** : sélection des champions, runes, builds d'OP.GG et de Data Dragon de Riot, minuteurs d'objectifs, conseils pour les cinq rôles.
- **iPhone** : la batterie, branché ou en Bluetooth.

</details>

<details>
<summary><b>Comment c'est fait</b></summary>
<br>

Un seul programme natif en Rust : Direct2D et `Windows.UI.Composition`, sans navigateur caché. Si WowIsland s'arrête ou se fige, un second processus remet la barre de Windows.

```
crates/
  motion/     les ressorts (de Smooth, MIT/Apache-2.0)
  shapes/     la géométrie arrondie (de Smooth, MIT/Apache-2.0)
  compose/    le rendu Direct2D/WARP et Windows.UI.Composition (de Smooth, MIT/Apache-2.0)
  core/       réglages, langues, disposition, recherche, presse-papiers, flux, quotas (GPL-3.0)
  platform/   le lien avec Windows : barre, son, réseau, énergie, zone de notification, épingles (GPL-3.0)
  wow/        ce que l'île sait : Gmail, codes, League, Claude, LocalSend, OCR, Mullvad, iPhone (GPL-3.0)
  shell/      tout ce que tu vois : la barre, l'île, les panneaux (GPL-3.0)
```

</details>

<details>
<summary><b>Le compiler toi-même</b></summary>
<br>

```bash
cargo test --workspace
cargo build --release --bin wowisland
```

Le programme est `target\release\wowisland.exe`. Il sait aussi dessiner n'importe laquelle de ses vues dans une image, sans toucher à l'écran :

```bash
target\release\wowisland.exe --render top-music out.png fr
target\release\wowisland.exe --render bar bar.png fr
```

`WOWISLAND_HOME` place le dossier des réglages ailleurs.

</details>

## Crédits

Fait par [Belius303](https://github.com/Belius303), avec l'aide de l'IA.

Le moteur natif, ses ressorts et la barre viennent de **[Smooth](https://github.com/fursonek/smooth)**, de fursonek. Voir [NOTICE.md](NOTICE.md).

WowIsland est sous licence **[GPL-3.0](LICENSE)** ; `motion`, `shapes` et `compose` restent sous MIT / Apache-2.0. La première génération, faite avec Tauri, est gardée sous le tag [`v0.2.1`](https://github.com/Belius303/wowisland/tree/v0.2.1).
