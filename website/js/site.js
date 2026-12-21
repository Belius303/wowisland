/* WowIsland — site vitrine. Vanilla JS, aucune dépendance.
   site.js : langue, navigation, lecteur de musique partagé, presse-papiers, îles embarquées, héros et téléchargement.
   desk.js (démo bureau), lab.js (vraie barre) et lol.js (sélection des champions) s'appuient sur window.WI. */
(() => {
  "use strict";

  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const ISLAND = "island.html"; // la vraie interface de l'île (ui/), nourrie par le site

  /* ------------------------------------------------------------ bus du site */
  const subs = {};
  const WI = (window.WI = {
    $, $$, reduced,
    lang: "fr",
    t: (fr, en) => (WI.lang === "en" ? en : fr),
    on(ev, fn) { (subs[ev] = subs[ev] || []).push(fn); },
    fire(ev, data) { (subs[ev] || []).forEach((fn) => { try { fn(data); } catch (e) { console.warn(e); } }); },
    host: {}, // rempli plus bas : ce que les îles demandent au « backend »
    islands: [],
    V: "3", // version des pages embarquées (island.html, bar.html) : à changer quand elles changent, contre le cache

  });

  /* ------------------------------------------------------------------ langue */
  const LS = "wi-lang";
  const META = {
    fr: { title: "WowIsland · La Dynamic Island pour Windows", desc: "Ta musique et ses paroles, tes codes de connexion déjà copiés, tes notifications et tes téléchargements, dans une île en haut de ton écran. Gratuit, pour Windows 10 et 11." },
    en: { title: "WowIsland · The Dynamic Island for Windows", desc: "Your music and its lyrics, your sign-in codes already copied, your notifications and downloads, in an island at the top of your screen. Free, for Windows 10 and 11." },
  };
  WI.lang = localStorage.getItem(LS) || ((navigator.language || "fr").toLowerCase().startsWith("fr") ? "fr" : "en");

  // Traduit un morceau de page (textes, HTML, alt, aria-label, placeholder) : data-en* = version anglaise.
  WI.translate = (root = document, l = WI.lang) => {
    const en = l === "en";
    for (const el of $$("[data-en]", root)) {
      if (el.dataset.fr === undefined) el.dataset.fr = el.textContent;
      el.textContent = en ? el.dataset.en : el.dataset.fr;
    }
    for (const el of $$("[data-en-html]", root)) {
      if (el.dataset.frHtml === undefined) el.dataset.frHtml = el.innerHTML;
      el.innerHTML = en ? el.dataset.enHtml : el.dataset.frHtml;
    }
    for (const el of $$("[data-en-alt]", root)) {
      if (el.dataset.frAlt === undefined) el.dataset.frAlt = el.alt;
      el.alt = en ? el.dataset.enAlt : el.dataset.frAlt;
    }
    for (const el of $$("[data-en-label]", root)) {
      if (el.dataset.frLabel === undefined) el.dataset.frLabel = el.getAttribute("aria-label") || "";
      el.setAttribute("aria-label", en ? el.dataset.enLabel : el.dataset.frLabel);
    }
    for (const el of $$("[data-en-ph]", root)) {
      if (el.dataset.frPh === undefined) el.dataset.frPh = el.placeholder;
      el.placeholder = en ? el.dataset.enPh : el.dataset.frPh;
    }
  };
  function applyLang(l, initial) {
    WI.lang = l;
    const en = l === "en";
    WI.translate(document, l);
    document.documentElement.lang = l;
    document.title = META[l].title;
    $('meta[name="description"]').content = META[l].desc;
    $("#langLabel").textContent = en ? "FR" : "EN";
    for (const b of $$("[data-lang]")) b.setAttribute("aria-pressed", String(b.dataset.lang === l));
    try { localStorage.setItem("island-lang", l); } catch {}
    if (!initial) WI.fire("lang", l);
  }
  function setLang(l) { if (l === WI.lang) return; localStorage.setItem(LS, l); applyLang(l); }

  /* ------------------------------------------------- presse-papiers partagé */
  // Le vrai presse-papiers quand le navigateur le permet, et une copie interne pour les champs de la démo.
  const clip = (WI.clip = {
    items: [], seq: 0, last: "",
    copy(text, opts = {}) {
      text = String(text);
      clip.last = text;
      const it = { id: ++clip.seq, kind: "text", text, at: Date.now(), pinned: false, app: opts.app || "" };
      clip.items.unshift(it);
      clip.items = clip.items.slice(0, 30);
      try { navigator.clipboard && navigator.clipboard.writeText(text).catch(() => {}); } catch {}
      for (const i of WI.islands) i.emit("clipboard", clip.items.map((x) => ({ ...x })));
      WI.fire("copy", it);
      return it;
    },
  });
  WI.host.clips = () => clip.items.map((x) => ({ ...x }));
  WI.host.clipCopy = (id) => { const it = clip.items.find((x) => x.id === id); if (it) { clip.last = it.text; try { navigator.clipboard.writeText(it.text).catch(() => {}); } catch {} } };

  /* --------------------------------------------- musique (Josh Woodward, CC BY 4.0) */
  const TRACKS = [
    { slug: "already-there", title: "Already There", album: "Ashes", dur: 221.2, cover: "assets/img/cover-already-there.webp" },
    { slug: "gravity", title: "Gravity", album: "Dirty Wings", dur: 235.5, cover: "assets/img/cover-gravity.webp" },
    { slug: "waiting-takes-time", title: "Waiting Takes Time", album: "Crawford Street", dur: 184.8, cover: "assets/img/cover-waiting.webp" },
  ];
  const abs = (u) => new URL(u, location.href).href;
  const audio = new Audio();
  audio.preload = "none";
  audio.volume = 0.8;
  /* Volume de la musique (0-100), le même partout : curseur de l'île, mixeur de l'île, curseur du faux Spotify.
     from = l'île d'où vient le réglage (elle est déjà à jour). */
  let vol = 80, master = 1;
  WI.volume = () => vol;
  WI.host.master = (m) => { master = Math.max(0, Math.min(1, m)); audio.volume = (vol / 100) * master; };
  WI.setVolume = (v, from) => {
    vol = Math.max(0, Math.min(100, Math.round(v)));
    audio.volume = (vol / 100) * master;
    for (const i of WI.islands) if (i.name !== from) i.call(`if (S.sp) { S.sp.volume = ${vol}; renderSpVolume(); if (S.mixerOpen) updMixRow("sp", "sp", ${vol / 100}, false); }`);
    WI.fire("volume", { v: vol, from });
  };
  // monter le volume depuis l'île, c'est vouloir entendre : le son s'active (le geste dans l'île compte pour la page)
  WI.host.volume = (v, from) => { WI.setVolume(v, from); if (vol > 0 && !WI.player.sound) WI.player.setSound(true); };
  // Au chargement, Already There « joue » sans le son (les paroles défilent) ; le son arrive au premier clic.
  const P = (WI.player = {
    tracks: TRACKS, idx: 0, playing: true, pos: 46, at: performance.now(), sound: false,
    get track() { return TRACKS[P.idx]; },
    position() {
      if (P.sound && audio.src && !audio.paused) return audio.currentTime;
      return Math.min(P.track.dur, P.pos + (P.playing ? (performance.now() - P.at) / 1000 : 0));
    },
    media() {
      const t = P.track;
      return { id: "Spotify.exe", title: t.title, artist: "Josh Woodward", album: t.album, app: "Spotify", playing: P.playing, position: P.position(), duration: t.dur, art: abs(t.cover), current: true };
    },
    broadcast() {
      const m = P.media();
      for (const i of WI.islands) i.emit("media", [m]);
      WI.fire("player", P);
    },
    freeze() { P.pos = P.position(); P.at = performance.now(); },
    load(i) {
      P.idx = (i + TRACKS.length) % TRACKS.length;
      P.pos = 0; P.at = performance.now();
      if (P.sound) { audio.src = "assets/music/" + P.track.slug + ".mp3"; audio.currentTime = 0; }
    },
    play(i, withSound = true) {
      if (i != null && i !== P.idx) P.load(i);
      if (withSound && !P.sound) P.setSound(true, false);
      P.freeze();
      P.playing = true;
      if (P.sound) startAudio();
      P.broadcast();
    },
    pause() { P.freeze(); P.playing = false; audio.pause(); P.broadcast(); },
    toggle() { P.playing ? P.pause() : P.play(); },
    next() { P.load(P.idx + 1); if (P.playing && P.sound) startAudio(); P.broadcast(); },
    prev() { if (P.position() > 4) P.seek(0); else { P.load(P.idx - 1); if (P.playing && P.sound) startAudio(); P.broadcast(); } },
    seek(s) { P.pos = Math.max(0, Math.min(P.track.dur - 0.5, s)); P.at = performance.now(); if (P.sound && audio.src) audio.currentTime = P.pos; P.broadcast(); },
    setSound(on, emit = true) {
      if (on === P.sound) return;
      P.freeze();
      P.sound = on;
      if (on) { audio.src = "assets/music/" + P.track.slug + ".mp3"; if (P.playing) startAudio(); }
      else audio.pause();
      for (const b of $$("[data-sound]")) b.classList.toggle("on", on), b.setAttribute("aria-pressed", String(on));
      if (emit) P.broadcast();
      WI.fire("sound", on);
    },
  });
  function startAudio() {
    const want = P.pos;
    const go = () => { try { audio.currentTime = want; } catch {} audio.play().catch(() => { P.setSound(false); }); };
    if (audio.readyState >= 1) go(); else { audio.addEventListener("loadedmetadata", go, { once: true }); audio.load(); }
  }
  audio.addEventListener("ended", () => { P.load(P.idx + 1); if (P.sound) startAudio(); P.broadcast(); });
  audio.addEventListener("playing", () => { P.pos = audio.currentTime; P.at = performance.now(); P.broadcast(); });
  // En silence, la piste suivante arrive quand la précédente se termine
  setInterval(() => {
    if (!P.playing) return;
    if (!P.sound && P.position() >= P.track.dur - 0.3) { P.load(P.idx + 1); P.broadcast(); return; }
    if (P.sound && !audio.paused) { P.pos = audio.currentTime; P.at = performance.now(); }
    P.broadcast(); // resynchronise les îles (la dérive de l'horloge reste sous la seconde)
  }, 5000);

  WI.host.control = (action) => {
    // la musique défile sans le son au chargement : le premier « play » donne le son au lieu de mettre en pause
    if (action === "play_pause" && P.playing && !P.sound) P.setSound(true);
    else if (action === "play_pause") P.toggle();
    else if (action === "next") P.next();
    else if (action === "prev" || action === "previous") P.prev();
  };
  WI.host.seek = (s) => P.seek(s);

  /* Paroles synchronisées : LRCLIB, comme l'appli (rien n'est stocké dans le site) */
  const LYR = {};
  // Même lecture du LRC que l'appli (src/lyrics.rs, parse_lrc). Les lignes vides restent : elles marquent la fin
  // d'une phrase avant un passage instrumental, et l'île s'y arrête au lieu de laisser la ligne précédente.
  function parseLrc(raw) {
    const out = [];
    let offset = 0;
    for (const row of raw.split(/\r?\n/)) {
      let rest = row.trim();
      if (!rest) continue;
      const off = rest.match(/^\[offset:\s*([+-]?\d+(?:\.\d+)?)\s*\]$/i);
      if (off) { offset = +off[1] / 1000; continue; }
      const times = [];
      for (let m; (m = rest.match(/^\[(\d+):(\d+(?:[.,]\d+)?)\]/)); rest = rest.slice(m[0].length)) times.push(+m[1] * 60 + +m[2].replace(",", "."));
      if (!times.length) continue; // balises [ar:], [ti:], [by:]…
      const text = rest.replace(/<\d+:\d+(?:[.,]\d+)?>/g, "").replace(/\s+/g, " ").trim(); // mot à mot (Enhanced LRC) : on garde le texte
      for (const t of times) out.push({ t: Math.max(0, t - offset), text });
    }
    out.sort((a, b) => a.t - b.t);
    return out.filter((l) => l.text).length >= 2 ? out : null;
  }
  /* Calage refait sur la voix isolée (le morceau moins sa version sans voix, publiée par Josh Woodward) : dans LRCLIB,
     certains refrains d'Already There arrivent jusqu'à 7 s en retard ou en avance. Ici, uniquement des temps, une valeur
     par ligne LRCLIB : le texte vient toujours de LRCLIB. ref = premier et dernier temps LRCLIB attendus ; si la fiche
     LRCLIB change, on garde ses propres temps. rests = passages sans chant (solo, fin) : l'île y affiche ♪. */
  const RESYNC = {
    "already-there": {
      ref: [15.87, 205.1], rests: [129.2],
      t: [14.3, 18, 21.9, 25.31, 28.9, 31.45, 36.1, 39.67, 42.9, 50.8, 57.5, 67.8, 72.8, 76.2, 79.8, 82.87, 86.9, 89.16, 94.1, 96.41, 101.4, 109, 115.7, 125.8, 143.8, 147.4, 151, 154.2, 158.3, 161.94, 165.3, 168.25, 172.15, 180.1, 188.28, 200.8],
    },
    gravity: {
      ref: [20.08, 218.57], rests: [208.4],
      t: [19.85, 28.18, 33.07, 38.88, 43.9, 49.3, 63.86, 72.44, 77.45, 82.72, 88.41, 96, 100.5, 106.16, 114.03, 116.08, 120.9, 129.04, 136.09, 140.79, 149.02, 150.6, 155.36, 172.77, 181.05, 186.04, 192.04, 196.99, 204.64, 214.8, 218.2],
    },
    "waiting-takes-time": { ref: [2.73, 172.41], rests: [31.6, 178.7], n: 33 }, // temps LRCLIB justes : seulement les silences
  };
  function resync(slug, lines) {
    const r = RESYNC[slug];
    const n = r ? (r.t ? r.t.length : r.n) : 0;
    const near = (a, b) => Math.abs(a - b) < 0.05;
    if (!r || lines.length !== n || !near(lines[0].t, r.ref[0]) || !near(lines[n - 1].t, r.ref[1])) return lines;
    const out = lines.map((l, i) => ({ t: r.t ? r.t[i] : l.t, text: l.text }));
    for (const t of r.rests) out.push({ t, text: "" });
    return out.sort((a, b) => a.t - b.t);
  }
  WI.host.lyrics = (a) => {
    const t = TRACKS.find((x) => x.title === a.title);
    if (!t) return Promise.resolve(null);
    if (LYR[t.slug]) return LYR[t.slug];
    const q = new URLSearchParams({ artist_name: "Josh Woodward", track_name: t.title, album_name: t.album, duration: String(Math.round(t.dur)) });
    LYR[t.slug] = fetch("https://lrclib.net/api/get?" + q)
      .then((r) => (r.ok ? r.json() : null))
      .then((j) => {
        const lines = j && j.syncedLyrics ? parseLrc(j.syncedLyrics) : null;
        return lines ? { lines: resync(t.slug, lines), synced: true, source: "lrclib" } : null;
      })
      .catch(() => { delete LYR[t.slug]; return null; });
    return LYR[t.slug];
  };

  /* ------------------------------------------------------- îles embarquées */
  // Chaque île est une iframe island.html (même origine) : on lui parle avec emit()/hov().
  class Island {
    constructor(host, name, opts = {}) {
      this.host = host; this.name = name; this.opts = opts;
      this.hovered = false; this.frame = null; this.win = null; this.isl = null; this.ready = false;
      this.queue = [];
      WI.islands.push(this);
    }
    mount() {
      if (this.frame) return;
      const f = document.createElement("iframe");
      f.title = "WowIsland";
      f.setAttribute("tabindex", "-1");
      f.src = `${ISLAND}?name=${this.name}&lang=${WI.lang}&v=${WI.V}`;
      f.addEventListener("load", () => this.onLoad(f));
      this.host.appendChild(f);
      this.frame = f;
    }
    reload() {
      if (!this.frame) return;
      this.frame.remove(); this.frame = null; this.ready = false; this.win = null; this.isl = null; this.hovered = false;
      this.mount();
    }
    onLoad(f) {
      let tries = 0;
      const wait = () => {
        const w = f.contentWindow, d = f.contentDocument;
        const isl = d && d.getElementById("island");
        if (w && w.__ready && isl && typeof w.hov === "function") return setTimeout(() => this.onReady(f, w, d, isl), 250);
        if (++tries < 120) setTimeout(wait, 100);
      };
      wait();
    }
    onReady(f, w, d, isl) {
      if (f !== this.frame) return;
      this.win = w; this.doc = d; this.isl = isl; this.ready = true;
      isl.addEventListener("pointerenter", (e) => { if (e.pointerType !== "touch") { this.real = true; this.hover(true); WI.fire("islandTouched", this); } });
      isl.addEventListener("pointerleave", (e) => { if (e.pointerType !== "touch") { this.real = false; this.hover(false); } });
      isl.addEventListener("pointerdown", (e) => { if (e.pointerType === "touch" && !this.hovered) { this.real = true; this.hover(true); WI.fire("islandTouched", this); } });
      d.addEventListener("pointerdown", (e) => { if (e.pointerType === "touch" && this.hovered && !isl.contains(e.target)) { this.real = false; this.hover(false); } });
      if (this.opts.music !== false) w.emit("media", [P.media()]);
      if (clip.items.length) w.emit("clipboard", clip.items.map((x) => ({ ...x })));
      for (const [n, p] of this.queue) w.emit(n, p);
      this.queue = [];
      setTimeout(() => { f.classList.add("ready"); this.opts.onReady && this.opts.onReady(this); }, 300);
    }
    emit(n, p) {
      if (n === "media" && this.opts.music === false) return;
      if (this.ready) { try { this.win.emit(n, p); } catch (e) { console.warn(e); } }
      else if (n !== "media" && n !== "clipboard") this.queue.push([n, p]);
    }
    hover(v) { if (this.hovered === v) return; this.hovered = v; try { this.win && this.win.hov(v); } catch {} this.opts.onHover && this.opts.onHover(v); WI.fire("islandHover", { island: this, on: v }); }
    call(fn) { try { return this.win && this.win.eval(fn); } catch (e) { console.warn(e); } }
    // ouvre l'île un moment (et un de ses outils), puis la referme si la souris n'est pas dessus
    peek(ms, code) {
      if (!this.ready) return;
      this.hover(true);
      if (code) setTimeout(() => this.call(code), 420);
      clearTimeout(this._pk);
      this._pk = setTimeout(() => { if (!this.real) this.hover(false); }, ms);
    }
    rect() { // zones visibles de l'île dans l'iframe : l'île, la bulle latérale et les flèches du mode compact
      if (!this.isl) return null;
      const r = this.isl.getBoundingClientRect();
      let x0 = r.left, x1 = r.right, y1 = r.bottom;
      for (const id of ["bubble", "arr-l", "arr-r"]) {
        const b = this.doc.getElementById(id);
        if (!b || !b.classList.contains("show")) continue;
        const q = b.getBoundingClientRect();
        x0 = Math.min(x0, q.left); x1 = Math.max(x1, q.right); y1 = Math.max(y1, q.bottom);
      }
      return { x0, x1, y1 };
    }
  }
  WI.Island = Island;

  // Seule la zone de l'île reçoit les clics : clip-path suit l'île (l'iframe fait 640 x 470).
  const clipped = new Set();
  WI.clipIsland = (isl) => { clipped.add(isl); if (clipped.size === 1) requestAnimationFrame(clipLoop); };
  function clipLoop() {
    for (const i of clipped) {
      const r = i.rect();
      if (!r || !i.frame) continue;
      const padX = 18, padY = 46; // marge pour l'ombre de l'île
      const left = Math.max(0, Math.floor(r.x0 - padX)), right = Math.max(0, Math.floor(640 - r.x1 - padX));
      const bottom = Math.min(470, Math.ceil(r.y1 + padY));
      const c = `inset(0px ${right}px ${470 - bottom}px ${left}px)`;
      if (c !== i._clip) { i.frame.style.clipPath = c; i._clip = c; }
      i.bottom = r.y1;
    }
    requestAnimationFrame(clipLoop);
  }

  // Île du haut : fixée sur toute la page, comme sur le bureau Windows.
  const topHost = $("#topIsland");
  const top = (WI.top = new Island(topHost, "top"));
  const islandState = { bottom: 46, scale: 1 };
  function fitTop() {
    const s = Math.min(1, (innerWidth - 12) / 640);
    islandState.scale = s;
    topHost.style.setProperty("--s", s.toFixed(3));
  }
  addEventListener("resize", fitTop, { passive: true });
  fitTop();
  (function track() { if (top.bottom != null) islandState.bottom = topHost.offsetTop + top.bottom * islandState.scale; requestAnimationFrame(track); })();
  // Quand une scène avec sa propre île est à l'écran, l'île du haut s'efface (une seule île à la fois).
  const away = new Set();
  WI.hideTopWhile = (el) => new IntersectionObserver(([e]) => {
    if (e.intersectionRatio > 0.25) away.add(el); else away.delete(el);
    topHost.classList.toggle("away", away.size > 0);
    if (away.size && top.hovered) top.hover(false);
  }, { threshold: [0, 0.25, 0.5] }).observe(el);
  // Scènes à taille fixe (bureau, labo, sélection LoL) mises à l'échelle de la page ; renvoie l'échelle courante.
  WI.fitStage = (wrap) => {
    const cs = getComputedStyle(wrap);
    const W = parseFloat(cs.getPropertyValue("--w")), H = parseFloat(cs.getPropertyValue("--h"));
    let s = 1;
    const fit = () => {
      s = Math.min(1, wrap.clientWidth / W);
      wrap.style.setProperty("--s", s.toFixed(4));
      wrap.style.height = Math.round(H * s) + "px";
    };
    new ResizeObserver(fit).observe(wrap);
    fit();
    return () => s;
  };
  // coordonnées d'un évènement dans le repère de la scène (non mise à l'échelle)
  WI.local = (stage, scale, e) => { const r = stage.getBoundingClientRect(), s = scale(); return { x: (e.clientX - r.left) / s, y: (e.clientY - r.top) / s }; };
  WI.lazy = (el, fn, margin = "700px") => new IntersectionObserver(([e], o) => { if (e.isIntersecting) { o.disconnect(); fn(); } }, { rootMargin: margin }).observe(el);

  WI.on("lang", () => { for (const i of WI.islands) i.reload(); });

  /* ------------------------------------------- shader du héros (WebGL) */
  // Portage de website/shaders/island-light.glsl (shader dessiné dans pen.dev).
  const FRAG = `precision highp float;
uniform vec2 u_resolution;uniform float u_time;uniform vec2 u_mouse;
uniform vec3 u_ground,u_core,u_halo,u_violet,u_blue;
uniform float u_source,u_spread,u_intensity,u_grid,u_grain;
float hash(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
float noise(vec2 p){vec2 i=floor(p),f=fract(p),u=f*f*(3.0-2.0*f);
return mix(mix(hash(i),hash(i+vec2(1.0,0.0)),u.x),mix(hash(i+vec2(0.0,1.0)),hash(i+vec2(1.0,1.0)),u.x),u.y);}
float fbm(vec2 p){float v=0.0,a=0.5;for(int i=0;i<5;i++){v+=a*noise(p);p=p*2.03+vec2(1.7,9.2);a*=0.5;}return v;}
void main(){
vec2 R=u_resolution,uv=gl_FragCoord.xy/R;float aspect=R.x/R.y,t=u_time;
vec2 src=vec2(0.5,1.0-u_source);
if(u_mouse.x>0.0||u_mouse.y>0.0){src.x+=(u_mouse.x/R.x-0.5)*0.05;}
vec2 d=uv-src;d.x*=aspect;
float below=max(-d.y,0.0);float width=0.07+below*u_spread;
float cone=exp(-pow(d.x/width,2.0)*1.7)*smoothstep(-0.01,0.10,below)*exp(-below*1.25);
float r=length(d*vec2(0.42,1.0));float glow=exp(-r*7.0);
float n=fbm(vec2(d.x*2.4,d.y*1.5+t*0.05)+vec2(fbm(d*3.1-t*0.03),0.0));
float vol=cone*(0.45+1.05*n);
float side=clamp(abs(d.x)/(width*1.7),0.0,1.0);
vec3 col=mix(u_core,u_halo,smoothstep(0.0,0.5,side+below*0.35));
col=mix(col,u_violet,smoothstep(0.35,0.85,side+below*0.3));
col=mix(col,u_blue,smoothstep(0.75,1.0,side));
vec3 c=u_ground;c+=col*vol*0.85*u_intensity;c+=mix(u_core,u_halo,0.45)*glow*0.55*u_intensity;
c+=u_blue*0.12*exp(-length((uv-vec2(0.0,1.0))*vec2(1.1,1.5))*2.0);
c+=u_violet*0.09*exp(-length((uv-vec2(1.0,0.7))*vec2(1.1,1.6))*2.2);
float horizon=0.30;
if(uv.y<horizon){float z=horizon-uv.y;float depth=0.055/(z+0.004);
vec2 g=vec2((uv.x-0.5)*aspect*depth*7.0,depth*2.2+t*0.18);vec2 gf=abs(fract(g)-0.5);
float fw=clamp(0.025*depth,0.02,0.45);float lines=max(smoothstep(0.5-fw,0.5,gf.x),smoothstep(0.5-fw,0.5,gf.y));
float fade=smoothstep(0.0,0.10,z)*smoothstep(horizon+0.02,0.06,z*0.6+0.12);
float center=exp(-pow((uv.x-0.5)*aspect*1.1,2.0));vec3 gridCol=mix(u_violet,u_halo,center*0.6);
c+=gridCol*lines*fade*(0.25+0.75*center)*u_grid*0.55;c+=mix(u_halo,u_violet,0.5)*exp(-z*26.0)*0.18*u_grid*center;}
float vig=smoothstep(1.25,0.35,length((uv-vec2(0.5,0.62))*vec2(aspect*0.62,1.0)));c*=mix(0.55,1.0,vig);
c+=(hash(gl_FragCoord.xy+fract(t)*91.7)-0.5)*u_grain;
gl_FragColor=vec4(c,1.0);}`;

  function heroShader() {
    const cv = $("#heroGl"), hero = $("#hero");
    const gl = cv.getContext("webgl", { antialias: false, alpha: false, powerPreference: "high-performance" });
    if (!gl) return;
    const sh = (type, src) => { const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s); if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s)); return s; };
    const pr = gl.createProgram();
    try {
      gl.attachShader(pr, sh(gl.VERTEX_SHADER, "attribute vec2 p;void main(){gl_Position=vec4(p,0.0,1.0);}"));
      gl.attachShader(pr, sh(gl.FRAGMENT_SHADER, FRAG));
      gl.linkProgram(pr);
    } catch (e) { console.warn(e); return; }
    gl.useProgram(pr);
    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const loc = gl.getAttribLocation(pr, "p");
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
    const U = (n) => gl.getUniformLocation(pr, n);
    const hex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
    gl.uniform3fv(U("u_ground"), hex("#05050F"));
    gl.uniform3fv(U("u_core"), hex("#FF7A59"));
    gl.uniform3fv(U("u_halo"), hex("#FF3D7F"));
    gl.uniform3fv(U("u_violet"), hex("#9B4DFF"));
    gl.uniform3fv(U("u_blue"), hex("#4F7CFF"));
    gl.uniform1f(U("u_spread"), 0.62);
    gl.uniform1f(U("u_intensity"), 1.05);
    gl.uniform1f(U("u_grid"), 0.34);
    gl.uniform1f(U("u_grain"), 0.045);
    const uRes = U("u_resolution"), uTime = U("u_time"), uMouse = U("u_mouse"), uSrc = U("u_source");
    let W = 0, H = 0, mouse = [0, 0], src = 0.06, visible = true, t0 = performance.now();
    const resize = () => {
      const r = hero.getBoundingClientRect();
      let dpr = Math.min(devicePixelRatio || 1, 1.5);
      const px = r.width * r.height * dpr * dpr;
      if (px > 2.4e6) dpr *= Math.sqrt(2.4e6 / px);
      W = cv.width = Math.max(1, Math.round(r.width * dpr));
      H = cv.height = Math.max(1, Math.round(r.height * dpr));
      gl.viewport(0, 0, W, H);
      gl.uniform2f(uRes, W, H);
    };
    new ResizeObserver(resize).observe(hero);
    resize();
    hero.addEventListener("pointermove", (e) => { const r = cv.getBoundingClientRect(); mouse = [(e.clientX - r.left) / r.width * W, (1 - (e.clientY - r.top) / r.height) * H]; });
    new IntersectionObserver(([e]) => { visible = e.isIntersecting; if (visible) requestAnimationFrame(draw); }).observe(hero);
    function draw(now) {
      // La lumière part du bas de l'île du haut, même quand on fait défiler la page.
      const r = hero.getBoundingClientRect();
      const target = Math.max(0.0, Math.min(0.9, (islandState.bottom - r.top - 4) / r.height));
      src += (target - src) * 0.12;
      gl.uniform1f(uSrc, src);
      gl.uniform1f(uTime, reduced ? 12 : (now - t0) / 1000);
      gl.uniform2f(uMouse, mouse[0], mouse[1]);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      if (visible && !reduced) requestAnimationFrame(draw);
    }
    requestAnimationFrame(draw);
    if (reduced) addEventListener("scroll", () => requestAnimationFrame(draw), { passive: true });
  }

  /* --------------------------------------- anneau du téléchargement */
  function ring() {
    const cv = $("#ring");
    if (!cv) return;
    const g = cv.getContext("2d");
    const dpr = Math.min(devicePixelRatio || 1, 2);
    cv.width = cv.height = 440 * dpr;
    g.scale(dpr, dpr);
    const N = 84, R = 118, MIN = 4, MAX = 52;
    const lerp = (a, b, t) => Math.round(a + (b - a) * t);
    const A = [0xa9, 0x7b, 0xff], B = [0x30, 0xd1, 0x58]; // violet de l'icône → vert du point
    const cols = Array.from({ length: N }, (_, i) => { const t = (1 - Math.cos((i / N) * Math.PI * 2)) / 2; return `rgb(${lerp(A[0], B[0], t)},${lerp(A[1], B[1], t)},${lerp(A[2], B[2], t)})`; });
    let visible = false;
    new IntersectionObserver(([e]) => { visible = e.isIntersecting; if (visible) requestAnimationFrame(draw); }).observe(cv);
    function draw(now) {
      const t = reduced ? 4 : now / 1000;
      g.clearRect(0, 0, 440, 440);
      g.lineCap = "round";
      g.lineWidth = 3;
      for (let i = 0; i < N; i++) {
        const a = (i / N) * Math.PI * 2 - Math.PI / 2;
        let v = 0.5 + 0.24 * Math.sin(t * 2.1 + i * 0.31) + 0.18 * Math.sin(t * 3.7 - i * 0.83) + 0.14 * Math.sin(t * 1.3 + i * 1.7);
        v = Math.max(0, Math.min(1, v)) ** 1.6;
        const h = MIN + (MAX - MIN) * v;
        const c = Math.cos(a), s = Math.sin(a);
        g.strokeStyle = cols[i];
        g.shadowColor = cols[i];
        g.shadowBlur = 10;
        g.beginPath();
        g.moveTo(220 + c * R, 220 + s * R);
        g.lineTo(220 + c * (R + h), 220 + s * (R + h));
        g.stroke();
      }
      if (visible && !reduced) requestAnimationFrame(draw);
    }
    requestAnimationFrame(draw);
  }

  /* --------------------------------------------------- détails */
  function reveal() {
    const els = $$(".reveal");
    if (reduced || !("IntersectionObserver" in window)) { els.forEach((e) => e.classList.add("in")); return; }
    const io = new IntersectionObserver((es) => { for (const e of es) if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); } }, { threshold: 0.12, rootMargin: "0px 0px -6% 0px" });
    els.forEach((e) => io.observe(e));
  }

  function nav() {
    const n = $("#nav");
    const on = () => n.classList.toggle("scrolled", scrollY > 24);
    addEventListener("scroll", on, { passive: true });
    on();
    $("#langBtn").addEventListener("click", () => setLang(WI.lang === "fr" ? "en" : "fr"));
    for (const b of $$("[data-lang]")) b.addEventListener("click", () => setLang(b.dataset.lang));
    for (const b of $$("[data-sound]")) b.addEventListener("click", () => P.setSound(!P.sound));
  }

  /* ------------------------------------------------------ démarrage */
  applyLang(WI.lang, true);
  nav();
  reveal();
  heroShader();
  ring();
  top.mount();
  WI.clipIsland(top);
})();
