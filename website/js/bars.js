/* WowIsland — la vraie barre (ui/bar.js) dans le site : chaque BarFrame est une iframe bar.html
   à qui le site répond à la place du backend Rust. Utilisée par la démo bureau et le labo de la barre. */
(() => {
  "use strict";
  const WI = window.WI;
  WI.bars = {};

  // Applis épinglées : les vraies icônes (assets/apps). Chemin = clé de regroupement des fenêtres.
  const APPS = {
    explorer: { path: "c:\\windows\\explorer.exe", name: "Explorateur de fichiers", en: "File Explorer", icon: "assets/apps/explorer.png" },
    zen: { path: "c:\\program files\\zen browser\\zen.exe", name: "Zen Browser", icon: "assets/apps/zen-browser-dark.png" },
    spotify: { path: "c:\\apps\\spotify\\spotify.exe", name: "Spotify", icon: "assets/apps/spotify.png" },
    discord: { path: "c:\\apps\\discord\\discord.exe", name: "Discord", icon: "assets/apps/discord-app.png" },
    steam: { path: "c:\\program files (x86)\\steam\\steam.exe", name: "Steam", icon: "assets/apps/steam.png" },
    vscode: { path: "c:\\apps\\vscode\\code.exe", name: "Visual Studio Code", icon: "assets/apps/vscode.png" },
    claude: { path: "c:\\apps\\claude\\claude.exe", name: "Claude", icon: "assets/apps/claude-ai-icon.png" },
    league: { path: "d:\\riot games\\league of legends\\leagueclient.exe", name: "League of Legends", icon: "assets/apps/league.png" },
    notepad: { path: "c:\\windows\\system32\\notepad.exe", name: "Bloc-notes", en: "Notepad", icon: "assets/apps/notepad.png" },
  };
  const PINS = ["explorer", "zen", "spotify", "discord", "steam", "vscode", "claude", "league"];
  const byPath = (p) => Object.values(APPS).find((a) => a.path === String(p || "").toLowerCase());
  WI.APPS = APPS;
  WI.appKey = (p) => Object.keys(APPS).find((k) => APPS[k].path === String(p || "").toLowerCase());

  // Les réglages de la barre de Belius303 (verre liquide, îlot central…), sans ses épingles ni sa ville.
  WI.BAR_PREFS = {
    v: 2,
    items: ["wow", "flex1", "trash", "gap1", "start", "search", "@pins", "apps", "flex2", "temp", "weather", "quick", "clock", "date", "tray"],
    center: true, style: "liquid", shape: "pill", tint: 15, blur: 3, refraction: 72, rim: 0, radius: 15,
    shadow: true, caps: true, accent: "#ff453a", logo: "white", indicator: "pill", icon: 105,
    previews: false, previewDelay: 350,
    variants: { clock: "time", date: "day", media: "full", temp: "gauge", weather: "compact" },
    clock: { h24: true, seconds: false, date: "short" },
    weather: { name: "Paris", lat: 48.85, lon: 2.35, unit: "c" },
    quick: ["wifi", "sound", "mic", "vpn", "battery", "bright"],
    allMonitors: true, searchMode: "wow",
    worldClocks: [{ name: "New York", tz: "America/New_York" }, { name: "Tokyo", tz: "Asia/Tokyo" }],
  };

  // Fond d'écran recadré à la taille exacte de la barre (le verre lit cette image pixel pour pixel).
  const wallCache = {};
  WI.fitWall = (src, w, h) => {
    const k = src + "|" + w + "x" + h;
    if (wallCache[k]) return wallCache[k];
    return (wallCache[k] = new Promise((res, rej) => {
      const img = new Image();
      img.onload = () => {
        const c = document.createElement("canvas");
        c.width = w; c.height = h;
        const g = c.getContext("2d");
        const s = Math.max(w / img.naturalWidth, h / img.naturalHeight);
        const dw = img.naturalWidth * s, dh = img.naturalHeight * s;
        g.drawImage(img, (w - dw) / 2, (h - dh) / 2, dw, dh);
        res(c.toDataURL("image/jpeg", 0.9));
      };
      img.onerror = rej;
      img.src = src;
    }));
  };

  class BarFrame {
    /* opts : { w, h, wall, prefs, passthrough, paintWall, windows(), launch(key), activate(id), close(id), onPrefs(p), onSettings() } */
    constructor(host, name, opts) {
      this.host = host; this.name = name; this.opts = opts;
      this.passthrough = !!opts.passthrough;
      this.paintWall = !!opts.paintWall;
      this.prefs = JSON.parse(JSON.stringify(opts.prefs || WI.BAR_PREFS));
      this.wallUrl = null;
      this.win = null;
      WI.bars[name] = this;
    }
    async mount() {
      if (this.frame) return;
      this.wallUrl = await WI.fitWall(this.opts.wall, this.opts.w, this.opts.h).catch(() => null);
      const f = (this.frame = document.createElement("iframe"));
      f.className = "bar-frame";
      f.title = "WowIsland Bar";
      f.setAttribute("tabindex", "-1");
      f.src = "bar.html?name=" + this.name + "&lang=" + WI.lang + "&v=" + WI.V;
      if (this.passthrough) f.style.pointerEvents = "none";
      this.host.appendChild(f);
    }
    reload() { if (!this.frame) return; this.frame.remove(); this.frame = null; this.win = null; this.mount(); }
    ready(w) {
      this.win = w;
      if (this.paintWall && this.wallUrl) { w.document.body.classList.add("wall"); w.document.body.style.backgroundImage = `url("${this.wallUrl}")`; }
      setTimeout(() => { this.frame.classList.add("ready"); this.opts.onReady && this.opts.onReady(this); }, 120);
    }
    emit(n, p) { try { this.win && this.win.emitBar(n, p); } catch (e) { console.warn(e); } }
    api() { return this.win && this.win.BAR; }
    windows() { return this.opts.windows ? this.opts.windows() : []; }
    syncWindows() { this.emit("bar-windows", this.windows()); }
    async setWall(src) {
      this.opts.wall = src;
      this.wallUrl = await WI.fitWall(src, this.opts.w, this.opts.h).catch(() => null);
      if (this.wallUrl && this.api()) this.api().setWall(this.wallUrl);
    }
    /* le passage des clics : l'iframe ne capte la souris que sur la barre et ses menus */
    release() { if (this.frame) this.frame.style.pointerEvents = "none"; }
    probe(x, y) {
      const a = this.api();
      const on = !!(a && a.hit(x, y));
      if (this.frame) this.frame.style.pointerEvents = on ? "auto" : "none";
      return on;
    }
    invoke(c, a) {
      const o = this.opts;
      switch (c) {
        case "bar_state":
          return Promise.resolve({
            windows: this.windows(),
            config: { pins: PINS.map((k) => APPS[k].path), size: "l", band: 64, pop: 400, prefs: this.prefs },
            wall: this.wallUrl,
            phone: null,
            tray: [["discord", "Discord"], ["steam", "Steam"], ["spotify", "Spotify"], ["claude", "Claude"]].map(([k, n]) => ({ key: k, tip: n, icon: APPS[k].icon, exe: APPS[k].path })),
            revealed: true,
          });
        case "bar_icon": {
          const app = byPath(a.exe);
          if (!app) return Promise.resolve(null);
          return Promise.resolve({ icon: app.icon, name: WI.lang === "en" && app.en ? app.en : app.name, match: { t: "path", v: app.path } });
        }
        case "bar_launch": { const k = WI.appKey(a.path); if (o.launch) o.launch(k); return Promise.resolve(null); }
        case "bar_activate": if (o.activate) o.activate(a.id); return Promise.resolve(null);
        case "bar_close": if (o.close) o.close(a.id); return Promise.resolve(null);
        case "bar_windows": return Promise.resolve(this.windows());
        case "bar_prefs_set": this.prefs = a.prefs; if (o.onPrefs) o.onPrefs(a.prefs); return Promise.resolve(null);
        case "bar_settings": if (o.onSettings) o.onSettings(a.section); return Promise.resolve(null);
        case "bar_pin": return Promise.resolve(PINS.map((k) => APPS[k].path));
        case "bar_set_pins": return Promise.resolve(a.pins);
        case "bar_thumbs": return Promise.resolve((a.list || []).map((t) => ({ id: t.id, w: 1600, h: 1000 })));
        case "media_control": WI.host.control(a.action); return Promise.resolve(null);
        case "bar_tray_click": case "bar_key": case "bar_focus": case "bar_pop_open": case "open_settings":
        case "restart_app": case "bar_quit": case "bar_end_task": case "bar_launch_admin":
          return Promise.resolve(null);
        default: return undefined; // le reste : les réponses de démo de bar.js (météo, réglages rapides, Claude…)
      }
    }
  }
  WI.BarFrame = BarFrame;
  WI.on("lang", () => { for (const k in WI.bars) WI.bars[k].reload(); });
})();
