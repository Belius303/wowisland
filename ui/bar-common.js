/* Partagé entre la barre et ses paramètres : préférences par défaut, catalogue des widgets, icônes météo. */
"use strict";

const BAR_FR = !window.I18N || I18N.lang !== "en";
const BT = (fr, en) => (BAR_FR ? fr : en);

const BAR_DEFAULTS = {
  v: 2,
  // disposition : une seule liste, tout se place où on veut. « flexN » = espace élastique, « gapN » = espace fixe,
  // « divN » = séparateur, « pin:<chemin> » = appli épinglée, « apps » = fenêtres ouvertes non épinglées.
  items: ["wow", "media", "flex1", "start", "search", "tasks", "@pins", "apps", "flex2", "temp", "weather", "claude", "phone", "tray", "quick", "clock", "desk"],
  center: true, // le groupe du milieu est centré sur l'écran (comme Windows 11)
  style: "liquid", // liquid | clear | frost | dark | light
  shape: "float", // full | float | pill
  tint: 15, // opacité du fond (%)
  blur: 3, // flou du verre (px)
  refraction: 72, // déformation des bords (%)
  rim: 70, // reflets du contour (%)
  radius: 22, // arrondi (px)
  shadow: true,
  caps: true, // capsules de verre derrière les widgets
  accent: "#ff375f",
  logo: "blood", // white | accent | blood | blue | color
  indicator: "pill", // pill | dot | none
  icon: 100, // taille des icônes (%)
  previews: true,
  previewDelay: 350,
  variants: { media: "full", clock: "stack", weather: "compact", temp: "gauge", date: "day" },
  clock: { h24: true, seconds: false, date: "short" },
  weather: { name: "", lat: null, lon: null, unit: "c" },
  quick: ["wifi", "sound"], // réglages rapides affichés, dans l'ordre
  allMonitors: true, // une barre sur chaque écran
  monitorWindows: false, // chaque barre ne montre que les fenêtres de son écran
  searchMode: "wow", // bouton Rechercher : « wow » (notre recherche) ou « windows »
  worldClocks: [
    { name: "New York", tz: "America/New_York" },
    { name: "Tokyo", tz: "Asia/Tokyo" },
  ],
};

function barMerge(p) {
  const d = JSON.parse(JSON.stringify(BAR_DEFAULTS));
  if (!p || typeof p !== "object") return d;
  for (const k in p) {
    if (p[k] && typeof p[k] === "object" && !Array.isArray(p[k]) && d[k] && typeof d[k] === "object" && !Array.isArray(d[k])) d[k] = { ...d[k], ...p[k] };
    else if (p[k] !== undefined) d[k] = p[k];
  }
  if (!Array.isArray(d.items) || !d.items.length) d.items = BAR_DEFAULTS.items.slice();
  if (!d.items.includes("apps")) d.items.push("apps");
  return d;
}

/* Catalogue : identifiant → catégorie, nom, description, variantes (le premier est le défaut). */
const BAR_CATALOG = {
  start: { cat: "win", name: ["Démarrer", "Start"], desc: ["Le bouton Windows", "The Windows button"] },
  search: { cat: "win", name: ["Recherche", "Search"], desc: ["Rechercher dans Windows", "Search Windows"] },
  tasks: { cat: "win", name: ["Vue des tâches", "Task view"], desc: ["Fenêtres et bureaux virtuels", "Windows and virtual desktops"] },
  apps: { cat: "win", name: ["Fenêtres ouvertes", "Open windows"], desc: ["Les applis lancées non épinglées", "Running apps that aren't pinned"], fixed: true },
  desk: { cat: "win", name: ["Afficher le bureau", "Show desktop"], desc: ["Le petit coin tout à droite", "The little corner on the far right"] },
  wow: { cat: "win", name: ["Menu WowIsland", "WowIsland menu"], desc: ["Réglages, relancer, quitter", "Settings, restart, quit"] },
  trash: { cat: "win", name: ["Corbeille", "Recycle Bin"], desc: ["Ouvre la corbeille", "Opens the Recycle Bin"] },

  temp: { cat: "sys", name: ["Température", "Temperature"], desc: ["Jauge °C, CPU et RAM", "°C gauge, CPU and RAM"], variants: [["gauge", "Jauge + barres", "Gauge + bars"], ["ring", "Jauge seule", "Gauge only"]] },
  cpu: { cat: "sys", name: ["Processeur", "CPU"], desc: ["Anneau de charge du CPU", "CPU load ring"] },
  ram: { cat: "sys", name: ["Mémoire", "Memory"], desc: ["Anneau de mémoire vive", "Memory ring"] },
  sysgraph: { cat: "sys", name: ["Activité", "Activity"], desc: ["Courbe CPU et RAM en direct", "Live CPU and RAM graph"] },
  net: { cat: "sys", name: ["Réseau", "Network"], desc: ["Débit reçu et envoyé", "Download and upload speed"] },
  tray: { cat: "sys", name: ["Icônes cachées", "Hidden icons"], desc: ["Icônes de notification", "Notification icons"] },
  quick: { cat: "sys", name: ["Réglages rapides", "Quick settings"], desc: ["Wi-Fi, son, Bluetooth, micro, luminosité, VPN… (clic droit sur chacun)", "Wi-Fi, sound, Bluetooth, mic, brightness, VPN… (right-click each)"] },
  mullvad: { cat: "sys", name: ["Mullvad VPN", "Mullvad VPN"], desc: ["Connexion et choix du pays en un clic", "Connect and pick a country in one click"] },
  phone: { cat: "sys", name: ["iPhone", "iPhone"], desc: ["Batterie de l'iPhone branché", "Battery of the plugged iPhone"] },

  media: { cat: "media", name: ["Musique", "Music"], desc: ["Pochette, titre, commandes", "Cover, title, controls"], variants: [["full", "Complet", "Full"], ["compact", "Compact", "Compact"], ["mini", "Pochette ronde", "Round cover"]] },

  weather: { cat: "weather", name: ["Météo", "Weather"], desc: ["Conditions actuelles", "Current conditions"], variants: [["compact", "Compact", "Compact"], ["detail", "Détails", "Details"], ["forecast", "Prévisions 3 jours", "3-day forecast"]] },
  sun: { cat: "weather", name: ["Lever et coucher", "Sunrise & sunset"], desc: ["Heures du soleil", "Sun times"] },

  clock: { cat: "time", name: ["Horloge", "Clock"], desc: ["Heure et date", "Time and date"], variants: [["stack", "Heure + date", "Time + date"], ["inline", "Sur une ligne", "One line"], ["time", "Heure seule", "Time only"], ["analog", "Analogique", "Analog"]] },
  date: { cat: "time", name: ["Date", "Date"], desc: ["Le jour du mois", "Day of the month"], variants: [["day", "Jour", "Day"], ["cal", "Calendrier", "Calendar"]] },
  world: { cat: "time", name: ["Horloges du monde", "World clocks"], desc: ["Deux villes au choix", "Two cities of your choice"] },
  progress: { cat: "time", name: ["Progression", "Progress"], desc: ["Jour, mois, année écoulés", "Day, month, year elapsed"] },

  claude: { cat: "ai", name: ["Claude", "Claude"], desc: ["Limites de session et de semaine", "Session and weekly limits"] },
};
const BAR_CATS = [
  ["win", "Windows et applis", "Windows & apps"],
  ["sys", "Système", "System"],
  ["media", "Musique", "Music"],
  ["weather", "Météo", "Weather"],
  ["time", "Heure", "Time"],
  ["ai", "IA", "AI"],
];
const barKind = (id) => (id.startsWith("pin:") ? "pin" : id === "@pins" ? "pins" : /^flex\d*$/.test(id) ? "flex" : /^gap\d*$/.test(id) ? "gap" : /^div\d*$/.test(id) ? "div" : id);

/* Liste réelle des éléments : les épingles déplacées une à une restent où elles sont, les autres prennent la place
   de « @pins » (ou se mettent devant les fenêtres ouvertes). Doublons et inconnus ignorés. */
function barFinal(items, pins) {
  const key = (p) => (p || "").toLowerCase();
  const pinKeys = (pins || []).map(key);
  const placed = new Set(items.filter((i) => i.startsWith("pin:")).map((i) => i.slice(4)));
  const loose = pinKeys.filter((k) => !placed.has(k)).map((k) => "pin:" + k);
  const out = [];
  const seen = new Set();
  let looseDone = false;
  for (const id of items) {
    if (seen.has(id)) continue;
    seen.add(id);
    const kind = barKind(id);
    if (kind === "pins") { out.push(...loose); looseDone = true; continue; }
    if (kind === "pin") { if (pinKeys.includes(id.slice(4))) out.push(id); continue; }
    if (id === "apps" && !looseDone) { out.push(...loose); looseDone = true; }
    if (kind in BAR_CATALOG || kind === "flex" || kind === "gap" || kind === "div") out.push(id);
  }
  if (!looseDone) out.push(...loose);
  return out;
}
/* Ajoute un élément là où on l'attend : widgets à droite devant la zone de notification, boutons Windows près des applis. */
function barAdd(list, kind, after) {
  const items = list.slice();
  let id = kind;
  if (kind === "flex" || kind === "gap" || kind === "div") { let n = 1; while (items.includes(kind + n)) n++; id = kind + n; }
  if (items.includes(id)) return { items, id };
  let at;
  if (after != null && items.includes(after)) at = items.indexOf(after) + 1;
  else {
    const cat = (BAR_CATALOG[kind] || {}).cat;
    if (cat === "win" && kind !== "desk") at = items.indexOf("apps");
    else if (id !== kind) at = items.indexOf("apps") + 1;
    else {
      at = ["tray", "quick", "clock", "desk"].map((x) => items.indexOf(x)).filter((i) => i >= 0)[0];
      if (at == null) at = items.length;
    }
  }
  items.splice(Math.max(0, at), 0, id);
  return { items, id };
}

/* Icônes des éléments (galerie de widgets, paramètres) : trait fin, couleur du texte ; c1/c2 = dégradé de la tuile. */
const BAR_ICONS = {
  start: ["#5cc8ff", "#1a7fe8", '<rect x="4" y="4" width="7" height="7" rx="1.4"/><rect x="13" y="4" width="7" height="7" rx="1.4"/><rect x="4" y="13" width="7" height="7" rx="1.4"/><rect x="13" y="13" width="7" height="7" rx="1.4"/>'],
  search: ["#8e8e93", "#5a5a60", '<circle cx="10.5" cy="10.5" r="6"/><path d="m15 15 5 5"/>'],
  tasks: ["#8e8e93", "#5a5a60", '<rect x="3.5" y="6" width="11" height="12" rx="2"/><path d="M17.5 7.5h1a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-1"/>'],
  apps: ["#64d2ff", "#0a84ff", '<rect x="3.5" y="5" width="7.5" height="6" rx="1.6"/><rect x="13" y="5" width="7.5" height="6" rx="1.6"/><rect x="3.5" y="13" width="7.5" height="6" rx="1.6"/><rect x="13" y="13" width="7.5" height="6" rx="1.6"/>'],
  pins: ["#ff9f0a", "#e0730a", '<path d="M9 3.5h6l-1 6 3.5 3.5h-11L10 9.5z"/><path d="M12 13v7.5"/>'],
  desk: ["#8e8e93", "#5a5a60", '<rect x="3.5" y="5" width="17" height="12" rx="2"/><path d="M9 20.5h6M12 17v3.5"/>'],
  wow: ["#48484f", "#1c1c20", '<rect x="4" y="9.5" width="16" height="5" rx="2.5" fill="currentColor" stroke="none"/>'],
  trash: ["#8e8e93", "#5a5a60", '<path d="M4.5 6.5h15M9.5 6.5V5c0-.8.6-1.4 1.4-1.4h2.2c.8 0 1.4.6 1.4 1.4v1.5M6.5 6.5l.9 12.2c.1 1 .9 1.8 1.9 1.8h5.4c1 0 1.8-.8 1.9-1.8l.9-12.2"/>'],
  temp: ["#ff6b5e", "#e0352b", '<path d="M10 14.5V5a2 2 0 0 1 4 0v9.5a4 4 0 1 1-4 0z"/><path d="M12 17.5v-6"/>'],
  cpu: ["#30d158", "#1a9e3e", '<rect x="6" y="6" width="12" height="12" rx="2.5"/><path d="M9.5 3v3M14.5 3v3M9.5 18v3M14.5 18v3M3 9.5h3M3 14.5h3M18 9.5h3M18 14.5h3"/>'],
  ram: ["#64d2ff", "#1a8fd8", '<rect x="3" y="7" width="18" height="10" rx="2"/><path d="M7 7v10M11 7v10M15 7v10M5 20v-3M19 20v-3"/>'],
  sysgraph: ["#bf5af2", "#8a2fd0", '<path d="M3 17l5-6 4 3 5-7 4 4"/><path d="M3 21h18"/>'],
  net: ["#30d158", "#1a9e3e", '<path d="M8 4v16M4 16l4 4 4-4M16 20V4M12 8l4-4 4 4"/>'],
  tray: ["#8e8e93", "#5a5a60", '<path d="m6.5 14.5 5.5-5.5 5.5 5.5"/>'],
  quick: ["#0a84ff", "#0060d0", '<path d="M3 9.5a13 13 0 0 1 18 0M6 12.8a8.6 8.6 0 0 1 12 0M9 16a4.3 4.3 0 0 1 6 0"/><circle cx="12" cy="19" r="1" fill="currentColor"/>'],
  mullvad: ["#44ad4d", "#2a7a33", '<path d="M12 3 4.5 6v5.5c0 4.6 3.2 8.3 7.5 9.5 4.3-1.2 7.5-4.9 7.5-9.5V6z"/>'],
  phone: ["#6e7b8c", "#45505e", '<rect x="7" y="3" width="10" height="18" rx="2.6"/><path d="M11 18h2"/>'],
  media: ["#ff375f", "#d0204a", '<path d="M9 18V6l10-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/>'],
  weather: ["#5ac8fa", "#2a8ce0", '<circle cx="9" cy="9" r="3.2"/><path d="M9 2.8v1.4M2.8 9h1.4M4.6 4.6l1 1M13.4 4.6l-1 1"/><path d="M8 19.5h9a3.5 3.5 0 0 0 .4-7 4.8 4.8 0 0 0-9.1 1.2A2.9 2.9 0 0 0 8 19.5z"/>'],
  sun: ["#ffb340", "#f07a0a", '<path d="M5 17a7 7 0 0 1 14 0M3 20h18M12 4v4M9.5 6.5 12 4l2.5 2.5"/>'],
  clock: ["#8e8e93", "#4a4a50", '<circle cx="12" cy="12" r="8.5"/><path d="M12 7v5l3.5 2"/>'],
  date: ["#ff453a", "#c81e14", '<rect x="4" y="5" width="16" height="15" rx="2.5"/><path d="M4 9.5h16M8.5 3v4M15.5 3v4"/>'],
  world: ["#30b0c7", "#16808f", '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.6 2.6 2.6 14.4 0 17M12 3.5c-2.6 2.6-2.6 14.4 0 17"/>'],
  progress: ["#5e5ce6", "#3a38c0", '<path d="M4 7h16M4 12h16M4 17h16" stroke-opacity=".35"/><path d="M4 7h11M4 12h6M4 17h14"/>'],
  claude: ["#f0915f", "#d0603a", '<path d="M12 3.5v17M3.5 12h17M6 6l12 12M18 6 6 18"/>'],
  flex: ["#3a3a3f", "#26262a", '<path d="M3.5 12h17M7 8.5 3.5 12 7 15.5M17 8.5l3.5 3.5-3.5 3.5"/>'],
  gap: ["#3a3a3f", "#26262a", '<path d="M5 8v8M19 8v8M8.5 12h7" stroke-dasharray="2 2.2"/>'],
  div: ["#3a3a3f", "#26262a", '<path d="M12 4.5v15"/>'],
};
function barIcon(kind, size = 16) {
  const i = BAR_ICONS[kind] || BAR_ICONS.apps;
  return `<svg viewBox="0 0 24 24" width="${size}" height="${size}" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">${i[2]}</svg>`;
}
function barTile(kind, size = 26) {
  const i = BAR_ICONS[kind] || BAR_ICONS.apps;
  return `<span class="tile" style="--c1:${i[0]};--c2:${i[1]};width:${size}px;height:${size}px">${barIcon(kind, Math.round(size * 0.6))}</span>`;
}

/* Météo : codes WMO → libellé et icône. */
function wxInfo(code, day = true) {
  const c = +code;
  const t = (fr, en, ic) => ({ label: BT(fr, en), icon: ic });
  if (c === 0) return t("Ensoleillé", "Sunny", day ? "sun" : "moon");
  if (c === 1) return t("Plutôt dégagé", "Mostly clear", day ? "sun" : "moon");
  if (c === 2) return t("Partiellement nuageux", "Partly cloudy", day ? "sunCloud" : "moonCloud");
  if (c === 3) return t("Couvert", "Overcast", "cloud");
  if (c === 45 || c === 48) return t("Brouillard", "Fog", "fog");
  if (c >= 51 && c <= 57) return t("Bruine", "Drizzle", "rain");
  if ((c >= 61 && c <= 67) || (c >= 80 && c <= 82)) return t("Pluie", "Rain", "rain");
  if ((c >= 71 && c <= 77) || c === 85 || c === 86) return t("Neige", "Snow", "snow");
  if (c >= 95) return t("Orage", "Thunderstorm", "storm");
  return t("—", "—", "cloud");
}
function wxIcon(kind, size = 24) {
  const sun = '<circle cx="12" cy="12" r="4.4" fill="#ffd34d"/><g stroke="#ffd34d" stroke-width="1.8" stroke-linecap="round"><path d="M12 2.6v2.2M12 19.2v2.2M2.6 12h2.2M19.2 12h2.2M5.4 5.4l1.5 1.5M17.1 17.1l1.5 1.5M5.4 18.6l1.5-1.5M17.1 6.9l1.5-1.5"/></g>';
  const moon = '<path d="M15.5 3.6a8.6 8.6 0 1 0 4.9 13.9A7 7 0 0 1 15.5 3.6z" fill="#cfd8ff"/>';
  const cloud = (y = 0, c = "#e9eef7") => `<path transform="translate(0 ${y})" d="M7.2 19h10.3a4.1 4.1 0 0 0 .5-8.2 5.6 5.6 0 0 0-10.7 1.4A3.4 3.4 0 0 0 7.2 19z" fill="${c}"/>`;
  const map = {
    sun, moon,
    sunCloud: '<g transform="translate(-3 -3) scale(.8)">' + sun + "</g>" + cloud(1.5),
    moonCloud: '<g transform="translate(-2 -3) scale(.75)">' + moon + "</g>" + cloud(1.5),
    cloud: cloud(0),
    fog: cloud(-2) + '<g stroke="#c9d2e0" stroke-width="1.6" stroke-linecap="round"><path d="M5 19.5h14M7 22h10"/></g>',
    rain: cloud(-2, "#d5ddea") + '<g stroke="#5cc8ff" stroke-width="1.8" stroke-linecap="round"><path d="m9 19.5-1 2.5M13 19.5l-1 2.5M17 19.5l-1 2.5"/></g>',
    snow: cloud(-2, "#e3e9f3") + '<g fill="#fff"><circle cx="8.5" cy="21" r="1.1"/><circle cx="12.5" cy="22" r="1.1"/><circle cx="16.5" cy="21" r="1.1"/></g>',
    storm: cloud(-2, "#b9c2d2") + '<path d="m12.8 17.5-2.6 3.6h2.2l-1.2 2.6 3.2-4h-2.2l1.4-2.2z" fill="#ffd34d"/>',
  };
  return `<svg class="wx" viewBox="0 0 24 24" width="${size}" height="${size}">${map[kind] || map.cloud}</svg>`;
}
