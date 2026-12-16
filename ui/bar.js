/* Barre des tâches WowIsland.
   Tout est un « élément » d'une seule liste (S.p.items) : boutons Windows, applis épinglées, widgets, espaces.
   On glisse n'importe quoi n'importe où ; le reste se règle dans « Paramètres de la barre ».
   Rien ne tourne en boucle sans raison : chaque mesure ne vit que si le widget qui l'affiche est sur la barre. */
"use strict";

const TAURI = window.__TAURI__;
const DEMO = !TAURI;
const invoke = DEMO ? (c, a) => demoInvoke(c, a) : TAURI.core.invoke;
const listen = DEMO ? (n, f) => demoListen(n, f) : TAURI.event.listen;
// barre de l'écran principal (« bar ») ou d'un autre écran (« barsec1 »…) : ses évènements propres portent son nom
const WLABEL = (() => { try { return window.__TAURI_INTERNALS__.metadata.currentWebview.label || "bar"; } catch { return "bar"; } })();
const EV = (n) => (WLABEL === "bar" ? n : `${n}/${WLABEL}`);
const FR = BAR_FR;
const T = BT;
const LOC = FR ? "fr-FR" : undefined;
const $ = (id) => document.getElementById(id);
const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
// hauteur d'un élément de la barre (les variables CSS en calc() ne se relisent pas en pixels)
const ihPx = () => Math.max(28, ($("bar").offsetHeight || 54) - 10);

const S = {
  p: barMerge(null),
  windows: [],
  pins: [],
  wall: null,
  medias: [],
  phone: null,
  claude: null,
  vol: null,
  tray: [],
  sys: null,
  temp: null,
  wx: null,
  order: new Map(), // applis non épinglées : ordre d'apparition (elles ne bougent pas toutes seules)
  icons: {},
  pop: null,
};

const SVG = {
  prev: '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M6 5.5h2v13H6zM20 5.8v12.4a.8.8 0 0 1-1.2.7L9.5 12.7a.8.8 0 0 1 0-1.4l9.3-6.2a.8.8 0 0 1 1.2.7z"/></svg>',
  next: '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M16 5.5h2v13h-2zM4 5.8v12.4a.8.8 0 0 0 1.2.7l9.3-6.2a.8.8 0 0 0 0-1.4L5.2 5.1A.8.8 0 0 0 4 5.8z"/></svg>',
  play: '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M7 4.8v14.4a1 1 0 0 0 1.5.9l11.6-7.2a1 1 0 0 0 0-1.8L8.5 3.9A1 1 0 0 0 7 4.8z"/></svg>',
  pause: '<svg viewBox="0 0 24 24" fill="currentColor"><rect x="5.5" y="4" width="4.6" height="16" rx="1.3"/><rect x="13.9" y="4" width="4.6" height="16" rx="1.3"/></svg>',
  wifi: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M2.5 9a14 14 0 0 1 19 0M5.5 12.3a9.5 9.5 0 0 1 13 0M8.6 15.6a5 5 0 0 1 6.8 0"/><circle cx="12" cy="19" r="1.3" fill="currentColor" stroke="none"/></svg>',
  spk: (v, m) => {
    const waves = m ? '<path d="m16 9.5 5 5M21 9.5l-5 5"/>' : (v > 0.01 ? '<path d="M15.5 9.2a4 4 0 0 1 0 5.6"/>' : "") + (v > 0.34 ? '<path d="M18.2 6.6a7.6 7.6 0 0 1 0 10.8"/>' : "");
    return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 9.5h3.2L11 5.5v13l-4.3-4H3.5z" fill="currentColor" fill-opacity=".25"/>${waves}</svg>`;
  },
  phone: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9"><rect x="7" y="3" width="10" height="18" rx="2.6"/><path d="M11 18h2" stroke-linecap="round"/></svg>',
  win: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="3.5" y="4.5" width="17" height="15" rx="2.2"/><path d="M3.5 8.5h17"/></svg>',
  plus: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>',
  check: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5"/></svg>',
  pin: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round"><path d="M9 3.5h6l-1 6 3.5 3.5h-11L10 9.5z"/><path d="M12 13v7.5" stroke-linecap="round"/></svg>',
  unpin: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M9 3.5h6l-1 6 3.5 3.5h-11L10 9.5z"/><path d="M12 13v7.5M4 4l16 16"/></svg>',
  close: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="m6.5 6.5 11 11M17.5 6.5l-11 11"/></svg>',
  gear: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><circle cx="12" cy="12" r="3"/><path d="M12 2.8v2.4M12 18.8v2.4M21.2 12h-2.4M5.2 12H2.8M18.5 5.5l-1.7 1.7M7.2 16.8l-1.7 1.7M18.5 18.5l-1.7-1.7M7.2 7.2 5.5 5.5" stroke-linecap="round"/></svg>',
  edit: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="14" width="18" height="6.5" rx="2"/><path d="M7 10V6.5M12 10V4M17 10V7.5"/></svg>',
  restart: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3"/><path d="M19.5 4.5v4h-4"/></svg>',
  power: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M12 3.5v8"/><path d="M7 6.3a7.5 7.5 0 1 0 10 0"/></svg>',
  mixer: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M6 4v16M12 4v16M18 4v16"/><circle cx="6" cy="14" r="2" fill="currentColor"/><circle cx="12" cy="8" r="2" fill="currentColor"/><circle cx="18" cy="16" r="2" fill="currentColor"/></svg>',
  chip: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="6" y="6" width="12" height="12" rx="2.5"/><path d="M9.5 3v3M14.5 3v3M9.5 18v3M14.5 18v3M3 9.5h3M3 14.5h3M18 9.5h3M18 14.5h3" stroke-linecap="round"/></svg>',
  claude: '<svg viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2.6" stroke-linecap="round"><path d="M12 3.5v17M3.5 12h17M6 6l12 12M18 6 6 18"/></svg>',
  start: '<svg viewBox="0 0 24 24"><rect x="3" y="3" width="8.6" height="8.6" rx="1.6"/><rect x="12.4" y="3" width="8.6" height="8.6" rx="1.6"/><rect x="3" y="12.4" width="8.6" height="8.6" rx="1.6"/><rect x="12.4" y="12.4" width="8.6" height="8.6" rx="1.6"/></svg>',
  search: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"><circle cx="10.5" cy="10.5" r="6.2"/><path d="m15.2 15.2 4.8 4.8"/></svg>',
  tasks: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><rect x="3.5" y="6" width="11" height="12" rx="2"/><path d="M17.5 7.5h1a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-1"/></svg>',
  trash: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 6.5h15M9.5 6.5V4.8c0-.7.6-1.3 1.3-1.3h2.4c.7 0 1.3.6 1.3 1.3v1.7M6.5 6.5l.9 12.2c.1 1 .9 1.8 1.9 1.8h5.4c1 0 1.8-.8 1.9-1.8l.9-12.2"/></svg>',
  up: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="m6.5 14.5 5.5-5.5 5.5 5.5"/></svg>',
  chevL: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="m14.5 6-6 6 6 6"/></svg>',
  chevR: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="m9.5 6 6 6-6 6"/></svg>',
  sunrise: '<svg viewBox="0 0 24 24" fill="none" stroke="#ffd34d" stroke-width="1.8" stroke-linecap="round"><path d="M5 17a7 7 0 0 1 14 0M3 20h18M12 4v4M9.5 6.5 12 4l2.5 2.5"/></svg>',
  sunset: '<svg viewBox="0 0 24 24" fill="none" stroke="#ff9f6b" stroke-width="1.8" stroke-linecap="round"><path d="M5 17a7 7 0 0 1 14 0M3 20h18M12 4v4M9.5 5.5 12 8l2.5-2.5"/></svg>',
};

/* ====================== verre liquide Apple (shader WebGL2 GPU + fallback Canvas2D, 0 % GPU au repos) ====================== */

const WALL_CACHE = { key: "", w: 0, h: 0, loading: false, img: null };
let _glassSig = "";
let _bakeCv = null;
let _glGlass = null;
function getGlGlass() {
  if (!_glGlass && window.LiquidGlassRenderer) _glGlass = new window.LiquidGlassRenderer();
  return _glGlass && !_glGlass.failed ? _glGlass : null;
}

function loadWallDataUrl(src) {
  if (!src) {
    WALL_CACHE.key = ""; WALL_CACHE.w = 0; WALL_CACHE.h = 0; WALL_CACHE.img = null; WALL_CACHE.loading = false;
    return;
  }
  const key = src.length + ":" + src.slice(-32);
  if (WALL_CACHE.key === key && (WALL_CACHE.w > 0 || WALL_CACHE.loading)) return;
  WALL_CACHE.key = key;
  WALL_CACHE.loading = true;
  const img = new Image();
  img.decoding = "async";
  img.onload = () => {
    if (WALL_CACHE.key !== key) return;
    WALL_CACHE.loading = false;
    WALL_CACHE.w = img.naturalWidth || innerWidth;
    WALL_CACHE.h = img.naturalHeight || 120;
    const gl = getGlGlass();
    if (gl && gl.uploadWall(img, key)) {
      // Texture déjà envoyée sur le GPU : on libère aussitôt le bitmap JS et la chaîne base64 (économie RAM)
      WALL_CACHE.img = null;
      S.wall = null;
    } else {
      WALL_CACHE.img = img;
    }
    _glassSig = "";
    layoutGlass();
  };
  img.onerror = () => { if (WALL_CACHE.key === key) WALL_CACHE.loading = false; };
  img.src = src;
}

function bakeGlassCanvasFallback(glassEl, img, w, h, rad, left, distBottom, wallH, pad, p) {
  const W = w + pad * 2, H = h + pad * 2;
  if (!_bakeCv) {
    _bakeCv = document.createElement("canvas");
    _bakeCv.className = "gw-cv";
  }
  if (_bakeCv.parentNode !== glassEl) glassEl.insertBefore(_bakeCv, glassEl.firstChild);
  if (_bakeCv.width !== W) _bakeCv.width = W;
  if (_bakeCv.height !== H) _bakeCv.height = H;
  _bakeCv.style.width = W + "px";
  _bakeCv.style.height = H + "px";

  const ctx = _bakeCv.getContext("2d", { willReadFrequently: true });
  const blurVal = clamp(+p.blur || 0, 0, 40);
  let filterStr = "none", useLens = false;
  if (p.style === "liquid") { filterStr = `blur(${blurVal}px) saturate(1.7) brightness(1.06)`; useLens = true; }
  else if (p.style === "light") { filterStr = `blur(${blurVal + 10}px) saturate(1.5)`; useLens = true; }
  else if (p.style === "frost") { filterStr = `blur(${blurVal + 16}px) saturate(1.8)`; }
  else if (p.style === "dark") { filterStr = `blur(${blurVal + 20}px) saturate(1.4)`; }

  // bande wallpaper ancrée en bas du moniteur (wallH px)
  const topInWall = wallH - distBottom - h;
  ctx.clearRect(0, 0, W, H);
  ctx.filter = filterStr;
  ctx.drawImage(img, -(left - pad), -(topInWall - pad), innerWidth, wallH);
  ctx.filter = "none";

  const k = clamp(p.refraction, 0, 100) / 100;
  if (useLens && k > 0.01) {
    const srcImg = ctx.getImageData(0, 0, W, H);
    const src = srcImg.data;
    const outImg = ctx.createImageData(W, H);
    const dst = outImg.data;
    dst.set(src);

    const hx = w / 2, hy = h / 2;
    const rr = Math.min(Math.max(rad, 6), hx, hy);
    const edge = Math.max(6, Math.min(h / 2 - 2, 18));
    const bx = hx - rr, by = hy - rr;
    const sR = 64 * k * 0.5, sG = 58 * k * 0.5, sB = 52 * k * 0.5;
    const Wm1 = W - 1, Hm1 = H - 1;
    const sdf = (x, y) => {
      const qx = Math.abs(x - pad - hx) - bx, qy = Math.abs(y - pad - hy) - by;
      return Math.hypot(qx > 0 ? qx : 0, qy > 0 ? qy : 0) + Math.min(qx > qy ? qx : qy, 0) - rr;
    };
    const yMin = Math.max(0, pad - 1), yMax = Math.min(H, pad + h + 1);
    const xMin = Math.max(0, pad - 1), xMax = Math.min(W, pad + w + 1);
    for (let y = yMin; y < yMax; y++) {
      const py = y + 0.5;
      for (let x = xMin; x < xMax; x++) {
        const px = x + 0.5;
        const s = sdf(px, py);
        if (s < 0 && s > -edge) {
          const gx = sdf(px + 1, py) - sdf(px - 1, py), gy = sdf(px, py + 1) - sdf(px, py - 1);
          const n = Math.hypot(gx, gy) || 1;
          const t = 1 + s / edge, m = t * t * t;
          const nx = -(gx / n) * m, ny = -(gy / n) * m;
          const xr = Math.min(Wm1, Math.max(0, (x + nx * sR + 0.5) | 0)), yr = Math.min(Hm1, Math.max(0, (y + ny * sR + 0.5) | 0));
          const xg = Math.min(Wm1, Math.max(0, (x + nx * sG + 0.5) | 0)), yg = Math.min(Hm1, Math.max(0, (y + ny * sG + 0.5) | 0));
          const xb = Math.min(Wm1, Math.max(0, (x + nx * sB + 0.5) | 0)), yb = Math.min(Hm1, Math.max(0, (y + ny * sB + 0.5) | 0));
          const di = (y * W + x) << 2;
          dst[di] = src[(yr * W + xr) << 2];
          dst[di + 1] = src[((yg * W + xg) << 2) + 1];
          dst[di + 2] = src[((yb * W + xb) << 2) + 2];
          dst[di + 3] = 255;
        }
      }
    }
    ctx.putImageData(outImg, 0, 0);
  }
  glassEl.classList.add("baked");
}

function layoutGlass() {
  const bar = $("bar");
  const glassEl = bar.querySelector(".glass");
  const gw = bar.querySelector(".gw");
  const r = bar.getBoundingClientRect();
  const w = Math.round(r.width), h = Math.round(r.height), pad = 30;
  const p = S.p;
  const glassy = p.style !== "clear";
  const hasWall = !!(S.wall || WALL_CACHE.key);
  bar.classList.toggle("nowall", !hasWall);

  if (S.wall) loadWallDataUrl(S.wall);

  const gl = getGlGlass();
  if (!hasWall || !glassy || w <= 0 || h <= 0) {
    if (_glassSig !== "off") {
      _glassSig = "off";
      if (gl) gl.clear(glassEl);
      glassEl.classList.remove("baked", "gl-ready");
      gw.style.backgroundImage = "";
    }
    layoutIcons();
    return;
  }

  const rad = parseFloat(getComputedStyle(bar).borderTopLeftRadius) || 0;
  const distBottom = Math.max(0, innerHeight - r.bottom);
  const wallH = WALL_CACHE.h || 120;
  const sig = `${WALL_CACHE.key}|${w}x${h}|${Math.round(r.left)},${Math.round(distBottom)}|${innerWidth}x${wallH}|${p.style}|${p.blur}|${p.refraction}|${p.tint}|${p.rim}|${rad}`;
  if (sig === _glassSig) {
    layoutIcons();
    return;
  }

  if (gl && gl.hasTex) {
    _glassSig = sig;
    gw.style.backgroundImage = "";
    gl.render({ glassEl, w, h, rad, left: r.left, distBottom, monW: innerWidth, wallH, p });
  } else if (WALL_CACHE.img && WALL_CACHE.img.complete && WALL_CACHE.img.naturalWidth > 0) {
    _glassSig = sig;
    gw.style.backgroundImage = "";
    bakeGlassCanvasFallback(glassEl, WALL_CACHE.img, w, h, rad, r.left, distBottom, wallH, pad, p);
  } else if (S.wall) {
    glassEl.classList.remove("baked", "gl-ready");
    const topInWall = wallH - distBottom - h;
    gw.style.backgroundImage = `url("${S.wall}")`;
    gw.style.backgroundSize = `${innerWidth}px ${wallH}px`;
    gw.style.backgroundPosition = `${-(r.left - pad)}px ${-(topInWall - pad)}px`;
  }
  layoutIcons();
}

// Reflet spéculaire Apple Liquid Glass réactif au survol (s'arrête totalement dès que le curseur quitte la barre)
$("bar").addEventListener("pointermove", (e) => {
  const gl = getGlGlass();
  if (!gl || !gl.hasTex) return;
  const r = $("bar").getBoundingClientRect();
  if (r.width > 0 && r.height > 0) {
    gl.setHover((e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height, true);
  }
}, { passive: true });
$("bar").addEventListener("pointerleave", () => {
  const gl = getGlGlass();
  if (gl) gl.setHover(gl.mouseX, gl.mouseY, false);
}, { passive: true });

// Une capsule commune derrière chaque suite d'icônes côte à côte (applis épinglées ou ouvertes, Rechercher,
// Vue des tâches…). Le bouton Démarrer, la corbeille, les widgets et les espaces coupent la suite.
// Les icônes d'une capsule (classe « inig ») ont des tuiles plus basses, posées dedans.
const ICON_KINDS = new Set(["search", "tasks", "pin", "apps", "tray"]);
function layoutIcons() {
  const layer = $("igl");
  if (!layer) return;
  const on = !!(S.p && S.p.caps) && !editing();
  const runs = [];
  let cur = null;
  for (const el of $("row").children) {
    const kind = barKind(el.dataset.id || "");
    const inRun = on && ICON_KINDS.has(kind);
    if (el.classList.contains("inig") !== inRun) el.classList.toggle("inig", inRun);
    if (!on) continue;
    const r = el.getBoundingClientRect();
    // élément caché (liste d'applis vide…) ou en cours de glisser : ne coupe pas la suite
    if (!r.width || el.classList.contains("dragging")) continue;
    if (inRun) {
      if (!cur) { cur = { l: r.left, r: r.right, c: r.top + r.height / 2 }; runs.push(cur); }
      else cur.r = Math.max(cur.r, r.right);
    } else cur = null;
  }
  if (!on) { if (layer.firstChild) layer.textContent = ""; return; }
  const base = $("bar").getBoundingClientRect();
  const z = FIT_Z || 1, h = ihPx() * z, pad = 4 * z;
  const html = runs.map((u) => `<i style="left:${(u.l - base.left - pad).toFixed(1)}px;top:${(u.c - base.top - h / 2).toFixed(1)}px;width:${(u.r - u.l + pad * 2).toFixed(1)}px;height:${h.toFixed(1)}px"></i>`).join("");
  if (layer.innerHTML !== html) layer.innerHTML = html;
}

/* ====================== préférences ====================== */

let prefsSig = "";
function applyPrefs(raw, force) {
  const p = barMerge(raw);
  const sig = JSON.stringify(p);
  if (sig === prefsSig && !force) return;
  prefsSig = sig;
  S.p = p;
  const root = document.documentElement, bar = $("bar");
  root.dataset.shape = p.shape;
  const accent = p.style === "light" && /^#?(?:fff|ffffff)$/i.test(String(p.accent || "").trim()) ? "#1d1e22" : p.accent;
  root.style.setProperty("--accent", accent);
  root.style.setProperty("--radius", clamp(+p.radius || 0, 0, 40) + "px");
  root.style.setProperty("--tint", clamp(+p.tint, 0, 100) / 100);
  root.style.setProperty("--rim", clamp(+p.rim, 0, 100) / 100);
  root.style.setProperty("--blur", clamp(+p.blur, 0, 40) + "px");
  root.style.setProperty("--icon", clamp(+p.icon || 100, 70, 150) / 100);
  root.classList.toggle("lightui", p.style === "light");
  for (const c of [...bar.classList]) if (c.startsWith("s-")) bar.classList.remove(c);
  bar.classList.add("s-" + p.style);
  bar.classList.toggle("shadow", !!p.shadow && p.style !== "clear");
  bar.classList.toggle("caps", !!p.caps);
  for (const c of [...root.classList]) if (c.startsWith("logo-") || c.startsWith("ind-")) root.classList.remove(c);
  root.classList.add("logo-" + p.logo, "ind-" + p.indicator);
  render();
  clockLoop();
  weatherLoop();
  sysLoop();
}
let saveT = 0, dirtyAt = 0;
const markDirty = () => (dirtyAt = Date.now());
function savePrefs() {
  markDirty();
  prefsSig = JSON.stringify(S.p);
  clearTimeout(saveT);
  saveT = setTimeout(() => invoke("bar_prefs_set", { prefs: S.p }).catch(() => {}), 120);
}

/* ====================== éléments de la barre ====================== */

const ELS = new Map(); // identifiant → élément (gardés d'un rendu à l'autre)
const keyOf = (exe) => (exe || "").toLowerCase();
const pinPath = (k) => S.pins.find((p) => keyOf(p) === k);

const finalItems = () => barFinal(S.p.items, S.pins);

function make(id) {
  const kind = barKind(id);
  const el = document.createElement(["flex", "gap", "div", "apps", "temp", "sysgraph", "net", "weather", "clock", "date", "world", "progress", "sun", "claude", "media"].includes(kind) ? "div" : "button");
  el.className = "it " + kind;
  el.dataset.id = id;
  const tip = (fr, en) => (el.dataset.tip = T(fr, en));
  switch (kind) {
    case "flex": el.dataset.label = T("élastique", "flexible"); break;
    case "gap": el.dataset.label = T("espace", "space"); break;
    case "start": el.classList.add("ib"); el.innerHTML = SVG.start; tip("Démarrer", "Start"); break;
    case "search": el.classList.add("ib"); el.innerHTML = SVG.search; tip("Rechercher", "Search"); break;
    case "tasks": el.classList.add("ib"); el.innerHTML = SVG.tasks; tip("Vue des tâches", "Task view"); break;
    case "trash": el.classList.add("ib"); el.innerHTML = SVG.trash; tip("Corbeille", "Recycle Bin"); break;
    case "wow": el.classList.add("ib"); el.innerHTML = '<span class="wowlogo"></span>'; tip("WowIsland", "WowIsland"); break;
    case "desk": tip("Afficher le bureau", "Show desktop"); break;
    case "tray": el.classList.add("ib", "small"); el.innerHTML = SVG.up + '<span class="cnt"></span>'; tip("Icônes cachées", "Hidden icons"); break;
    case "pin": el.classList.add("app"); el.dataset.k = id.slice(4); break;
    case "apps": break;
    case "media":
      el.classList.add("cap");
      el.innerHTML = `<button class="art" data-act="mopen"></button><div class="stk" data-act="mopen"><b class="mt"></b><span class="ma"></span></div><button class="mb" data-act="mprev">${SVG.prev}</button><button class="mb big" data-act="mplay"></button><button class="mb" data-act="mnext">${SVG.next}</button>`;
      break;
    default: el.classList.add("cap");
  }
  if (!["flex", "gap", "div"].includes(kind) && kind !== "apps" && kind !== "pin") el.insertAdjacentHTML("beforeend", `<span class="x" data-act="remove">${SVG.close}</span>`);
  if (kind === "flex" || kind === "gap" || kind === "div") el.insertAdjacentHTML("beforeend", `<span class="x" data-act="remove">${SVG.close}</span>`);
  if (kind === "pin") el.insertAdjacentHTML("beforeend", `<span class="x" data-act="remove">${SVG.close}</span>`);
  return el;
}

function render() {
  const row = $("row");
  const list = finalItems();
  const want = new Set(list);
  for (const [id, el] of ELS) if (!want.has(id)) { el.remove(); ELS.delete(id); }
  let prev = null;
  for (const id of list) {
    let el = ELS.get(id);
    if (!el) { el = make(id); ELS.set(id, el); }
    const next = prev ? prev.nextSibling : row.firstChild;
    if (el !== next) row.insertBefore(el, next);
    prev = el;
  }
  for (const id of list) {
    const k = barKind(id);
    const v = S.p.variants[k];
    const el = ELS.get(id);
    for (const c of [...el.classList]) if (c.startsWith("v-")) el.classList.remove(c);
    if (v) el.classList.add("v-" + v);
  }
  renderApps();
  updateAll();
  if (fitRO) for (const el of row.children) fitRO.observe(el);
  requestAnimationFrame(() => { fit(); balance(); layoutGlass(); sendRects(); });
}
const has = (kind) => finalItems().some((id) => barKind(id) === kind);
const elsOf = (kind) => [...ELS.entries()].filter(([id]) => barKind(id) === kind).map(([, e]) => e);

// Écran plus petit (ou à 125 %) : la barre prévue pour le grand écran déborde. On resserre
// d'abord les marges, puis on réduit l'ensemble (jusqu'à 80 %, la même taille qu'un écran à 100 %
// quand celui-ci est à 125 %), puis on masque les textes du lecteur, et on réduit encore au besoin.
var FIT_Z = 1;
function fit() {
  const row = $("row"), bar = $("bar");
  const over = () => row.scrollWidth - row.clientWidth > 1;
  // Chemin rapide : si rien ne déborde et aucun ajustement n'est actif, éviter tout reflow inutile
  if (FIT_Z === 1 && !bar.classList.contains("fit1") && !bar.classList.contains("fit2") && !over()) return;
  row.style.zoom = ""; FIT_Z = 1;
  bar.classList.remove("fit1", "fit2");
  for (const f of row.children) if (f.classList.contains("flex")) f.style.flex = "";
  if (!over() || editing()) return;
  bar.classList.add("fit1");
  if (!over()) return;
  const zoomTo = (min) => {
    const z = Math.max(min, Math.min(1, (FIT_Z * row.clientWidth) / row.scrollWidth));
    if (z < FIT_Z - 0.001) { FIT_Z = z; row.style.zoom = String(z); }
  };
  zoomTo(0.8);
  if (!over()) return;
  bar.classList.add("fit2");
  if (!over()) return;
  zoomTo(0.6);
}
var fitT = 0; // var / function : appelables avant cette ligne au démarrage
function fitSoon() { if (!fitT) fitT = setTimeout(() => { fitT = 0; fit(); balance(); layoutGlass(); }, 30); }

// Centre exact : le groupe entre les deux premiers espaces élastiques est centré sur l'écran.
function balance() {
  const flex = [...$("row").children].filter((e) => e.classList.contains("flex"));
  for (const f of flex) f.style.flex = "";
  if (!S.p.center || flex.length < 2 || S.p.shape === "pill" || editing()) return;
  const [a, b] = flex;
  const row = $("row").getBoundingClientRect();
  const w = (el) => el.getBoundingClientRect().width;
  const kids = [...$("row").children].filter((e) => e.classList.contains("flex") || getComputedStyle(e).display !== "none");
  const ia = kids.indexOf(a), ib = kids.indexOf(b);
  const gap = 5;
  const sum = (arr) => arr.reduce((s, e) => s + w(e) + gap, 0);
  const L = sum(kids.slice(0, ia)) + 8, C = sum(kids.slice(ia + 1, ib)) - gap, R = sum(kids.slice(ib + 1)) + 8;
  const half = row.width / 2;
  const sa = half - C / 2 - L - gap, sb = half - C / 2 - R - gap;
  if (sa < 0 || sb < 0) return; // pas la place : on laisse les espaces se partager
  // mesures à l'écran, largeurs CSS avant la réduction (zoom)
  a.style.flex = `0 0 ${sa / (FIT_Z || 1)}px`;
  b.style.flex = `0 0 ${sb / (FIT_Z || 1)}px`;
}
new ResizeObserver(fitSoon).observe($("bar"));
$("row").addEventListener("animationend", () => layoutIcons()); // applis qui apparaissent (zoom d'entrée)
// contenu qui change de largeur (titre du morceau, applis ouvertes, icône chargée, horloge…)
// (var : render() peut tourner avant cette ligne au démarrage)
var fitRO = new ResizeObserver(fitSoon);
const fitWatch = () => { for (const el of $("row").children) fitRO.observe(el); };
fitWatch();
setInterval(() => {
  if (document.hidden) return;
  const row = $("row");
  if (row && row.scrollWidth - row.clientWidth > 1) fitSoon();
}, 15000); // filet de sécurité léger (ResizeObserver + MutationObserver gèrent déjà le temps réel)
new MutationObserver(() => { fitWatch(); fitSoon(); }).observe($("row"), { childList: true });

function updateAll() {
  renderMedia();
  renderClaude();
  renderPhone();
  renderTray();
  renderQuick();
  renderClock();
  renderWeather();
  renderSysWidgets();
  fitSoon();
}

/* ====================== applis ====================== */

// exécutables partagés par plusieurs applis : jamais reconnus par leur seul nom
const GENERIC_EXE = new Set(["pwsh.exe", "powershell.exe", "cmd.exe", "python.exe", "pythonw.exe", "java.exe", "javaw.exe", "node.exe", "electron.exe", "rundll32.exe", "dllhost.exe", "launcher.exe", "update.exe", "app.exe", "game.exe", "start.exe", "msedgewebview2.exe", "wscript.exe", "mshta.exe"]);
function pinOwns(pinKey, exeLow) {
  if (!exeLow) return false;
  if (pinKey === exeLow) return true;
  const m = S.icons[pinKey] && S.icons[pinKey].match;
  if (!m) return false;
  if (m.t === "path") {
    if (m.v === exeLow) return true;
    // même exe installé ailleurs (dossier versionné après une mise à jour, lecteur différent…)
    const base = (p) => p.slice(p.lastIndexOf("\\") + 1);
    const b = base(m.v);
    return b === base(exeLow) && !GENERIC_EXE.has(b);
  }
  if (m.t === "name") return exeLow.endsWith("\\" + m.v);
  if (m.t === "pkg") return exeLow.includes(m.n) && exeLow.includes(m.p);
  return false;
}
function groups() {
  const map = new Map();
  for (const p of S.pins) map.set(keyOf(p), { exe: p, pinned: true, wins: [] });
  const pinKeys = [...map.keys()];
  const mine = S.p && S.p.monitorWindows && S.myMon ? S.myMon : 0;
  for (const w of S.windows) {
    if (mine && w.mon && w.mon !== mine) continue;
    const low = keyOf(w.exe);
    const owner = pinKeys.find((pk) => pinOwns(pk, low));
    const k = owner || low || "#" + w.id;
    if (!map.has(k)) map.set(k, { exe: w.exe, pinned: false, wins: [] });
    map.get(k).wins.push(w);
    if (!owner && !S.order.has(k)) S.order.set(k, S.order.size + 1000);
  }
  for (const [, g] of map) g.wins.sort((a, b) => a.id - b.id);
  return map;
}
let GROUPS = new Map();
const groupByKey = (k) => GROUPS.get(k);

function loadIcon(exe, id) {
  const k = keyOf(exe) || "#" + id;
  if (k in S.icons) return;
  S.icons[k] = undefined;
  invoke("bar_icon", { exe: exe || "", id: id ?? null }).then((r) => {
    S.icons[k] = r || null;
    renderApps();
  }).catch(() => { S.icons[k] = null; });
}
function appName(k, g) {
  const ic = S.icons[k];
  if (ic && ic.name) return ic.name;
  if (g && g.wins.length) return g.wins[0].title;
  return ((g && g.exe) || "").split("\\").pop().replace(/\.(exe|lnk)$/i, "");
}
function appFace(k, g) {
  loadIcon(g.exe, g.wins[0] ? g.wins[0].id : null);
  const ic = S.icons[k];
  return ic && ic.icon ? `<img src="${ic.icon}" alt="">` : `<span class="ph">${esc((appName(k, g) || "?").trim()[0] || "?")}</span>`;
}
function appState(el, k, g) {
  el.classList.toggle("run", g.wins.length > 0);
  el.classList.toggle("on", g.wins.some((w) => w.active));
  el.classList.toggle("many", g.wins.length > 1);
  el.classList.toggle("flash", g.wins.some((w) => w.flash));
  el.dataset.tip = g.wins.length === 1 ? g.wins[0].title : appName(k, g);
}

const seen = new Set();
function renderApps() {
  fitSoon();
  GROUPS = groups();
  // épingles, où qu'elles soient
  for (const el of elsOf("pin")) {
    const k = el.dataset.k, g = GROUPS.get(k);
    if (!g) continue;
    const face = appFace(k, g);
    const cur = el.querySelector("img,.ph");
    if (!cur || cur.outerHTML !== face) { if (cur) cur.remove(); el.insertAdjacentHTML("afterbegin", face); }
    appState(el, k, g);
  }
  // fenêtres des applis non épinglées
  const box = ELS.get("apps");
  if (box) {
    const run = [...GROUPS.entries()].filter(([, g]) => !g.pinned && g.wins.length).sort((a, b) => S.order.get(a[0]) - S.order.get(b[0]));
    const html = run.map(([k, g]) => `<button class="app${seen.has(k) ? "" : " enter"}" data-k="${esc(k)}">${appFace(k, g)}</button>`).join("");
    if (box.dataset.sig !== html) { box.innerHTML = html; box.dataset.sig = html; }
    for (const b of box.children) { const g = GROUPS.get(b.dataset.k); if (g) appState(b, b.dataset.k, g); }
    for (const [k] of run) seen.add(k);
  }
  if (S.pop && S.pop.kind === "app") softPop();
  if (PK.key) peekRefresh();
}

function onApp(b, e) {
  const k = b.dataset.k, g = groupByKey(k);
  if (!g) return;
  // comme Windows : Ctrl+Maj+clic = en administrateur, Maj+clic = nouvelle fenêtre
  if (e && e.shiftKey && e.ctrlKey && g.exe) { closePop(); peekHide(); invoke("bar_launch_admin", { path: g.exe }).catch(() => {}); return; }
  if (e && e.shiftKey && g.exe) { launch(g.exe); return; }
  if (!g.wins.length) { launch(g.exe); return; }
  if (g.wins.length === 1) { closePop(); peekHide(); invoke("bar_activate", { id: g.wins[0].id }); return; }
  if (S.p.previews) { clearTimeout(PK.t); if (PK.key === k) peekHide(); else peekShow(k, b); }
  else togglePop("app", k, b);
}
function launch(exe) {
  peekHide();
  // la recherche a le focus : on lance d'abord (le droit de passer devant vient de nous), puis on le rend
  if (S.pop && S.pop.kind === "search") {
    $("pop").classList.add("hide");
    const done = () => closePop();
    invoke("bar_launch", { path: exe }).catch(() => {}).finally(done);
    setTimeout(done, 1500);
    return;
  }
  closePop();
  invoke("bar_launch", { path: exe }).catch(() => {});
}

/* ====================== aperçus des fenêtres (survol) ====================== */

const PK = { key: null, anchor: null, t: 0, h: 0, sig: "" };
function peekShow(k, anchor) {
  const g = groupByKey(k);
  if (!g || !g.wins.length || DRAG.on || editing()) return peekHide();
  closePop();
  hideTip();
  PK.key = k;
  PK.anchor = anchor;
  const wins = g.wins.slice(0, 8);
  PK.sig = wins.map((w) => w.id + (w.min ? "m" : "") + (w.active ? "a" : "") + w.title).join("|");
  Promise.all([syncBarHeight(), invoke("bar_thumbs", { list: wins.map((w) => ({ id: w.id })) })]).then(([, sizes]) => {
    if (PK.key !== k) return;
    requestAnimationFrame(() => {
    if (PK.key !== k) return;
    sizes = Array.isArray(sizes) ? sizes : [];
    let H = 128;
    const ar = wins.map((w) => { const s = sizes.find((x) => x.id === w.id); return s && s.w > 0 && s.h > 0 ? clamp(s.w / s.h, 0.5, 2.6) : 1.6; });
    const total = () => ar.reduce((t, a) => t + clamp(H * a, 140, 300) + 18, 12);
    while (total() > innerWidth - 40 && H > 60) H -= 8;
    const pk = $("peek");
    pk.innerHTML = wins.map((w, i) => {
      const cw = Math.round(clamp(H * ar[i], 140, 300));
      const icon = appFace(k, g);
      return `<div class="pv${w.active ? " cur" : ""}" data-id="${w.id}" style="--w:${cw + 12}px;--h:${H}px"><div class="hd">${icon}<span>${esc(w.title)}</span><button class="x" data-close="${w.id}">${SVG.close}</button></div><div class="slot">${w.min ? `<div>${icon}<small>${T("Réduite", "Minimized")}</small></div>` : ""}</div></div>`;
    }).join("");
    pk.classList.remove("hide");
    const a = anchor.getBoundingClientRect();
    const pw = pk.offsetWidth;
    pk.style.left = clamp(a.left + a.width / 2 - pw / 2, 8, innerWidth - pw - 8) + "px";
    const list = wins.map((w, i) => {
      if (w.min) return { id: w.id };
      const slot = pk.children[i].querySelector(".slot").getBoundingClientRect();
      // l'image garde ses proportions, centrée dans sa case
      let tw = slot.width, th = tw / ar[i];
      if (th > slot.height) { th = slot.height; tw = th * ar[i]; }
      return { id: w.id, x: slot.left + (slot.width - tw) / 2, y: slot.top + (slot.height - th) / 2, w: tw, h: th };
    });
    invoke("bar_thumbs", { list }).catch(() => {});
    sendRects();
    });
  }).catch(() => {});
}
function peekHide() {
  clearTimeout(PK.t);
  clearTimeout(PK.h);
  if (!PK.key) return;
  PK.key = null;
  PK.anchor = null;
  $("peek").classList.add("hide");
  $("peek").innerHTML = "";
  invoke("bar_thumbs", { list: [] }).catch(() => {});
  syncBarHeight();
  sendRects();
}
function peekRefresh() {
  const g = groupByKey(PK.key);
  if (!g || !g.wins.length || !PK.anchor || !PK.anchor.isConnected) return peekHide();
  const sig = g.wins.slice(0, 8).map((w) => w.id + (w.min ? "m" : "") + (w.active ? "a" : "") + w.title).join("|");
  if (sig !== PK.sig) peekShow(PK.key, PK.anchor);
}
const peekLater = () => { clearTimeout(PK.h); PK.h = setTimeout(peekHide, 260); };
$("peek").addEventListener("pointerenter", () => clearTimeout(PK.h));
$("peek").addEventListener("pointerleave", peekLater);
$("peek").addEventListener("click", (e) => {
  const x = e.target.closest("[data-close]");
  if (x) { e.stopPropagation(); invoke("bar_close", { id: Number(x.dataset.close) }); return; }
  const c = e.target.closest(".pv");
  if (c) { invoke("bar_activate", { id: Number(c.dataset.id) }); peekHide(); }
});
$("peek").addEventListener("auxclick", (e) => {
  const c = e.target.closest(".pv");
  if (c && e.button === 1) invoke("bar_close", { id: Number(c.dataset.id) });
});

/* ====================== clics sur la barre ====================== */

$("row").addEventListener("click", (e) => {
  if (DRAG.justDropped) return;
  const actEl = e.target.closest("[data-act]");
  const it = e.target.closest(".it");
  if (actEl && actEl.dataset.act === "remove" && it) { e.stopPropagation(); removeItem(it.dataset.id); return; }
  if (editing()) return;
  const app = e.target.closest(".app");
  if (app) { onApp(app, e); return; }
  if (!it) { closePop(); return; }
  const act = actEl ? actEl.dataset.act : "";
  const kind = barKind(it.dataset.id);
  if (kind === "media") { mediaAct(act); return; }
  switch (kind) {
    case "search": if (S.p.searchMode === "windows") { closePop(); invoke("bar_key", { which: "search" }); } else togglePop("search", "search", it); break;
    case "start": case "tasks": closePop(); invoke("bar_key", { which: kind }); break;
    case "desk": closePop(); invoke("bar_key", { which: "desktop" }); break;
    case "trash": launch("shell:RecycleBinFolder"); break;
    case "wow": togglePop("menu", "menu", it); break;
    case "tray": togglePop("tray", "tray", it); break;
    case "quick": { const c = e.target.closest("[data-q]"); quickClick(c && c.dataset.q, it); break; }
    case "mullvad": togglePop("vpn", "vpn", it); break;
    case "clock": case "date": case "world": case "progress": closePop(); invoke("bar_key", { which: "notif" }); break;
    case "temp": case "cpu": case "ram": case "sysgraph": case "net": togglePop("sys", "sys", it); break;
    case "claude":
      if (act === "cprev" || act === "cnext") { clSwitch(act === "cprev" ? -1 : 1); break; }
      togglePop("claude", "claude", it); refreshClaude(); break;
    case "phone": togglePop("phone", "phone", it); break;
    case "weather": case "sun": if (S.p.weather.lat == null) openSettings("weather"); else togglePop("weather", "weather", it); break;
  }
});
$("row").addEventListener("wheel", (e) => {
  const it = e.target.closest(".it.claude.multi");
  if (!it || editing()) return;
  e.preventDefault();
  clSwitch(e.deltaY > 0 ? 1 : -1);
}, { passive: false });
$("row").addEventListener("auxclick", (e) => {
  if (e.button !== 1) return;
  const b = e.target.closest(".app");
  const g = b && groupByKey(b.dataset.k);
  if (g && g.exe) launch(g.exe);
});
$("row").addEventListener("contextmenu", (e) => {
  e.preventDefault();
  e.stopPropagation();
  peekHide();
  const app = e.target.closest(".app");
  if (app) { openPop("app", app.dataset.k, app, { menu: true }); return; }
  const it = e.target.closest(".it");
  if (it && barKind(it.dataset.id) === "quick") { const c = e.target.closest("[data-q]"); quickMenu(c && c.dataset.q, it); return; }
  if (it && barKind(it.dataset.id) === "mullvad") { togglePop("vpn", "vpn", it); return; }
  if (it && barKind(it.dataset.id) === "start") { closePop(); invoke("bar_key", { which: "winx" }); return; }
  openPop("menu", "menu", { getBoundingClientRect: () => ({ left: e.clientX, width: 0 }), isConnected: true }, { item: it ? it.dataset.id : null });
});
$("bar").addEventListener("contextmenu", (e) => {
  e.preventDefault();
  openPop("menu", "menu", { getBoundingClientRect: () => ({ left: e.clientX, width: 0 }), isConnected: true });
});
// survol d'une appli ouverte → aperçu
$("row").addEventListener("pointerover", (e) => {
  const b = e.target.closest(".app");
  if (!b || !S.p.previews || DRAG.on || editing()) return;
  clearTimeout(PK.h);
  const g = groupByKey(b.dataset.k);
  if (!g || !g.wins.length) { if (PK.key) peekLater(); return; }
  if (PK.key === b.dataset.k) return;
  clearTimeout(PK.t);
  PK.t = setTimeout(() => peekShow(b.dataset.k, b), PK.key ? 60 : clamp(+S.p.previewDelay || 350, 0, 2000));
});
$("row").addEventListener("pointerout", (e) => {
  const b = e.target.closest(".app");
  if (!b || (e.relatedTarget && b.contains(e.relatedTarget))) return;
  clearTimeout(PK.t);
  if (PK.key) peekLater();
});
$("row").addEventListener("wheel", (e) => {
  const it = e.target.closest(".it");
  if (!it || editing()) return;
  const kind = barKind(it.dataset.id);
  if (kind === "quick") quickWheel(e);
  if (kind === "media") { const m = curMedia(); if (m) invoke("media_volume", { id: m.id, app: m.app || "", delta: e.deltaY < 0 ? 0.04 : -0.04 }).catch(() => {}); }
}, { passive: true });

function openSettings(section) {
  closePop();
  invoke("bar_settings", { section: section || null }).catch(() => {});
}

/* ====================== menus ====================== */

let _popExpanded = false, _popResizeUntil = 0;
function syncBarHeight() {
  const need = !!(S.pop || PK.key || editing());
  if (need === _popExpanded) return Promise.resolve();
  _popExpanded = need;
  _popResizeUntil = Date.now() + 350;
  return invoke("bar_pop_open", { on: need }).catch(() => {});
}
function openPop(kind, key, anchor, opt = {}) {
  peekHide();
  S.pop = { kind, key, anchor, ...opt };
  syncBarHeight();
  renderPop();
}
function togglePop(kind, key, anchor, opt) {
  if (S.pop && S.pop.kind === kind && S.pop.key === key) closePop();
  else openPop(kind, key, anchor, opt);
}
function closePop() {
  if (!S.pop) return;
  if (S.pop.kind === "search") invoke("bar_focus", { on: false }).catch(() => {});
  S.pop = null;
  $("pop").classList.add("hide");
  $("pop").innerHTML = "";
  for (const e of elsOf("tray")) e.classList.remove("open");
  hideTip();
  syncBarHeight();
  sendRects();
}
const mi = (icon, text, attrs = "", extra = "", cls = "") => `<button class="mi ${cls}" ${attrs}>${icon || ""}<span class="tx">${esc(text)}</span>${extra}</button>`;

/* Mise à jour d'un menu ouvert (fenêtres, icônes animées…) : jamais entre l'appui et le relâchement
   d'un clic (le bouton serait remplacé et le clic perdu), et seulement si son contenu a changé. */
let popPressed = false, popPending = false;
$("pop").addEventListener("pointerdown", () => { popPressed = true; }, true);
const popRelease = () => { popPressed = false; if (popPending) { popPending = false; softPop(); } };
addEventListener("pointerup", popRelease, true);
addEventListener("pointercancel", popRelease, true);
addEventListener("blur", popRelease);
function softPop() {
  if (!S.pop) return;
  if (popPressed) { popPending = true; return; }
  renderPop(true);
}

function renderPop(soft) {
  const p = $("pop");
  const P = S.pop;
  if (!P) return closePop();
  let html = "";
  if (P.kind === "app") {
    const g = groupByKey(P.key);
    if (!g) return closePop();
    const ic = S.icons[P.key];
    html += `<div class="hd">${ic && ic.icon ? `<img src="${ic.icon}">` : ""}<span>${esc(appName(P.key, g))}</span></div>`;
    for (const w of g.wins) html += mi(SVG.win, w.title, `data-act="win" data-id="${w.id}"`, `<span class="x" data-act="close" data-id="${w.id}">${SVG.close}</span>`, w.active ? "cur" : "");
    if (P.menu) {
      if (g.wins.length) html += `<div class="sep"></div>`;
      if (g.exe) html += mi(SVG.plus, T("Nouvelle fenêtre", "New window"), `data-act="launch"`);
      if (g.exe) html += g.pinned ? mi(SVG.unpin, T("Désépingler", "Unpin"), `data-act="unpin"`) : mi(SVG.pin, T("Épingler à la barre", "Pin to taskbar"), `data-act="pin"`);
      if (g.wins.length) html += mi(SVG.close, g.wins.length > 1 ? T("Fermer toutes les fenêtres", "Close all windows") : T("Fermer la fenêtre", "Close window"), `data-act="closeall"`);
      if (g.wins.length) html += mi(SVG.chip, T("Terminer la tâche", "End task"), `data-act="endtask"`, "", "danger");
    }
  } else if (P.kind === "menu") {
    if (P.item && !(BAR_CATALOG[barKind(P.item)] || {}).fixed && !P.item.startsWith("pin:")) {
      const c = BAR_CATALOG[barKind(P.item)];
      html += mi(SVG.close, T("Retirer « ", "Remove “") + (c ? T(...c.name) : T("l'espace", "the space")) + T(" »", "”"), `data-act="rm" data-id="${esc(P.item)}"`);
      html += `<div class="sep"></div>`;
    }
    html += mi(SVG.gear, T("Paramètres de la barre…", "Taskbar settings…"), `data-act="barset"`);
    html += mi(SVG.edit, T("Modifier la barre", "Edit the taskbar"), `data-act="edit"`);
    html += mi(SVG.plus, T("Ajouter des widgets…", "Add widgets…"), `data-act="widgets"`);
    html += `<div class="sep"></div>`;
    html += mi(SVG.chip, T("Gestionnaire des tâches", "Task Manager"), `data-act="taskmgr"`, `<span class="k">${T("Ctrl+Maj+Échap", "Ctrl+Shift+Esc")}</span>`);
    html += mi('<span class="wowlogo" style="width:16px;height:7px"></span>', T("Réglages de WowIsland", "WowIsland settings"), `data-act="settings"`);
    html += `<div class="sep"></div>`;
    html += mi(SVG.restart, T("Relancer WowIsland", "Restart WowIsland"), `data-act="restart"`);
    html += mi(SVG.power, T("Quitter WowIsland", "Quit WowIsland"), `data-act="quit"`, "", "danger");
  } else if (P.kind === "claude") {
    const accs = S.claudeAcc || [], cur = clIdx();
    html += `<div class="hd"><span class="claude">${clLogo(cur)}</span><span class="grow">${T("Limites Claude", "Claude limits")}</span></div>`;
    if (!accs.length || !accs.some((a) => a.usage && a.usage.length)) html += `<div class="sub">${T("Pas de données (connecte-toi à Claude Code).", "No data (sign in to Claude Code).")}</div>`;
    // qui se réinitialise en premier (semaine) : la réponse claire à « lequel finit quand »
    if (accs.length > 1) {
      const order = accs.map((a, i) => ({ a, i, rd: (() => { const w = (a.usage || []).find((q) => q.key === "seven_day"); return w && w.resets_at ? resetDay(w.resets_at) : null; })() })).filter((x) => x.rd).sort((x, y) => x.rd.t - y.rd.t);
      if (order.length) html += `<div class="clorder"><span class="t">${T("Fin de semaine", "Week ends")}</span>${order.map((x) => `<span class="${x.i === cur ? "cur" : ""}">${clLogo(x.i)}<b>${esc(clLabel(x.a, x.i))}</b><em>${esc(x.rd.long)}</em></span>`).join(`<i>→</i>`)}</div>`;
    }
    accs.forEach((a, i) => {
      if (accs.length > 1) html += `<div class="clacc${i === cur ? " cur" : ""}" data-act="cpick" data-i="${i}">${clLogo(i)}<span class="grow"><b>${esc(clLabel(a, i))}</b><small>${esc(a.email || "")}${a.plan ? " · " + esc(String(a.plan).replace(/^./, (c) => c.toUpperCase())) : ""}</small></span>${a.id !== "main" ? `<button class="clrm" data-act="crm" data-acc="${esc(a.id)}" title="${T("Retirer ce compte de l'île", "Remove this account from the island")}">${SVG.close}</button>` : ""}</div>`;
      const qs = a.usage || [];
      if (!qs.length && accs.length > 1) html += `<div class="sub">${T("Pas de données pour ce compte.", "No data for this account.")}</div>`;
      for (const q of qs) {
        const name = { five_hour: T("Session (5 h)", "Session (5 h)"), seven_day: T("Semaine", "Week"), seven_day_opus: "Opus", seven_day_sonnet: "Sonnet" }[q.key] || q.key;
        const rd = q.key.startsWith("seven_day") && q.resets_at ? resetDay(q.resets_at) : null;
        const when = rd ? `reset ${rd.long} · ${rd.hour}` : q.resets_at ? resetIn(q.resets_at) : "";
        html += `<div class="q"><div class="l"><b>${esc(name)}</b><span>${Math.round(q.pct)} %${when ? " · " + esc(when) : ""}</span></div><div class="tb${q.pct >= 90 ? " full" : q.pct >= 70 ? " hot" : ""}"><s style="width:${clamp(q.pct, 2, 100)}%"></s></div></div>`;
      }
    });
    for (const d of S.claudeDup || []) {
      const same = accs.find((a) => a.id === d.same_as);
      const who = same ? clLabel(same, accs.indexOf(same)) + (same.email ? ` (${same.email})` : "") : "";
      html += `<div class="cldup"><b>${T("Compte en double", "Duplicate account")}</b><span>${T(`Le compte ajouté est connecté au même compte que ${esc(who)}. Déconnecte-toi de claude.ai dans ton navigateur, reconnecte-toi avec l'autre compte, puis clique sur « Reconnecter ».`, `The added account is signed in to the same account as ${esc(who)}. Sign out of claude.ai in your browser, sign in with the other account, then click "Sign in again".`)}</span>`
        + `<div class="row2"><button data-act="crelog" data-acc="${esc(d.id)}">${T("Reconnecter", "Sign in again")}</button><button class="clrm2" data-act="crm" data-acc="${esc(d.id)}">${T("Retirer", "Remove")}</button></div></div>`;
    }
    html += `<div class="sep"></div>`;
    html += mi(SVG.plus, T("Ajouter un autre compte Claude", "Add another Claude account"), `data-act="cadd"`);
  } else if (P.kind === "mixer") {
    html += `<div class="hd">${SVG.mixer}<span>${T("Volume", "Volume")}</span></div><div id="mix"><div class="sub">…</div></div>`;
    html += `<div class="sep"></div>` + mi(SVG.gear, T("Paramètres rapides de Windows", "Windows quick settings"), `data-act="quick"`);
    html += mi(SVG.edit, T("Personnaliser les réglages rapides…", "Customize quick settings…"), `data-act="qedit"`);
    loadMixer();
  } else if (P.kind === "widgets") {
    html += widgetGallery();
  } else if (P.kind === "sys") {
    html += `<div class="hd"><span>${T("Processeur et mémoire", "CPU and memory")}</span></div>`;
    html += `<canvas id="bigspark" class="bigspark" width="720" height="180"></canvas>`;
    html += `<div class="kv"><div>${T("Processeur", "CPU")}<b id="p-cpu">–</b></div><div>${T("Mémoire", "Memory")}<b id="p-ram">–</b></div><div>${T("Température", "Temperature")}<b id="p-temp">–</b></div><div>${T("Réseau", "Network")}<b id="p-net" style="font-size:12px">–</b></div></div>`;
    html += mi(SVG.chip, T("Gestionnaire des tâches", "Task Manager"), `data-act="taskmgr"`);
  } else if (P.kind === "phone") {
    const ph = S.phone || {};
    html += `<div class="hd">${SVG.phone}<span>${esc(ph.name || "iPhone")}</span></div>`;
    let sub;
    if (ph.connected && ph.battery != null) sub = `${T("Batterie", "Battery")} ${ph.battery} %${ph.charging ? T(" · en charge", " · charging") : ""}`;
    else if (ph.error) sub = ph.error;
    else sub = T("Branche ton iPhone en USB (et déverrouille-le) pour voir sa batterie ici.", "Plug your iPhone in over USB (and unlock it) to see its battery here.");
    html += `<div class="sub">${esc(sub)}</div>`;
  } else if (P.kind === "tray") {
    const list = S.tray || [];
    if (!list.length) html += `<div class="sub">${T("Aucune icône pour l'instant.", "No icons yet.")}</div>`;
    else {
      // grille compacte façon Windows 11 : jamais plus de 5 colonnes, remplie ligne par ligne
      const cols = Math.min(5, Math.max(1, Math.ceil(Math.sqrt(list.length))));
      html += `<div class="tgrid" style="--cols:${cols}">` + list.map((t) => `<button class="ti" data-tk="${esc(t.key)}" data-tip="${esc(t.tip || (t.exe || "").split("\\").pop())}"><img src="${t.icon}" alt="" draggable="false"></button>`).join("") + `</div>`;
    }
  } else if (P.kind === "weather") {
    html += weatherPop();
  } else if (["wifi", "mic", "bt", "bright", "vpn", "qmore", "qedit"].includes(P.kind)) {
    html += quickPop(P);
  } else if (P.kind === "search") {
    html += `<div class="sbox">${SVG.search}<input id="sq" type="text" autocomplete="off" spellcheck="false" placeholder="${T("Rechercher des applis, réglages, le web…", "Search apps, settings, the web…")}"></div><div id="sres" class="sres"></div>`;
  }
  if (soft && p.dataset.kind === P.kind && p._html === html) { placePop(); return; }
  p.innerHTML = html;
  p._html = html;
  p.dataset.kind = P.kind;
  p.classList.remove("hide");
  for (const e of elsOf("tray")) e.classList.toggle("open", P.kind === "tray");
  if (P.kind === "sys") { updateSysPop(); sysLoop(); }
  if (P.kind === "search") searchOpen();
  placePop();
}

function placePop() {
  const P = S.pop, p = $("pop");
  if (!P) return;
  const a = P.anchor && P.anchor.isConnected ? P.anchor.getBoundingClientRect() : null;
  const pw = p.offsetWidth;
  const cx = a ? a.left + a.width / 2 : innerWidth / 2;
  p.style.left = clamp(cx - pw / 2, 8, innerWidth - pw - 8) + "px";
  sendRects();
}

$("pop").addEventListener("click", (e) => {
  const ti = e.target.closest(".ti");
  if (ti) { e.stopPropagation(); clearTimeout(trayT); if (e.detail >= 2) { trayClick(ti, "double"); closePop(); return; } trayClick(ti, "left"); trayT = setTimeout(() => { if (S.pop && S.pop.kind === "tray") closePop(); }, 420); return; }
  const b = e.target.closest("[data-act]");
  if (!b) return;
  e.stopPropagation();
  const act = b.dataset.act;
  const id = b.dataset.id ? Number(b.dataset.id) : null;
  const g = S.pop && S.pop.kind === "app" ? groupByKey(S.pop.key) : null;
  switch (act) {
    case "win": closePop(); invoke("bar_activate", { id }); break;
    case "close": invoke("bar_close", { id }); break;
    case "closeall": closePop(); for (const w of g ? g.wins : []) invoke("bar_close", { id: w.id }); break;
    case "endtask": {
      // deux clics : la tâche est tuée sans enregistrer (comme le Gestionnaire des tâches)
      if (!b.classList.contains("armed")) {
        b.classList.add("armed");
        const tx = b.querySelector(".tx");
        if (tx) tx.textContent = T("Confirmer : tout fermer sans enregistrer", "Confirm: kill without saving");
        clearTimeout(b._t); b._t = setTimeout(() => { if (b.isConnected) { b.classList.remove("armed"); if (tx) tx.textContent = T("Terminer la tâche", "End task"); } }, 4000);
        break;
      }
      closePop();
      if (g && g.wins.length) invoke("bar_end_task", { ids: g.wins.map((w) => w.id) }).catch(() => {});
      break;
    }
    case "launch": if (g) launch(g.exe); break;
    case "pin": if (g) pinApp(g.exe, true); closePop(); break;
    case "unpin": if (g) pinApp(g.exe, false); closePop(); break;
    case "settings": closePop(); invoke("open_settings"); break;
    case "barset": openSettings(); break;
    case "edit": closePop(); setEditing(true); break;
    case "widgets": openPop("widgets", "widgets", $("e-add").isConnected && editing() ? $("e-add") : S.pop.anchor); break;
    case "rm": closePop(); removeItem(b.dataset.id); break;
    case "wadd": addItem(b.dataset.wid); renderPop(); break;
    case "wrm": removeItem(finalItems().find((x) => barKind(x) === b.dataset.wid)); renderPop(); break;
    case "taskmgr": closePop(); invoke("bar_key", { which: "taskmgr" }); break;
    case "quick": closePop(); invoke("bar_key", { which: "quick" }); break;
    case "wxset": openSettings("weather"); break;
    case "restart": closePop(); invoke("restart_app"); break;
    case "quit": closePop(); invoke("bar_quit"); break;
    case "cpick": { const d = +b.dataset.i - clIdx(); if (d) clSwitch(d); break; }
    case "cadd": closePop(); invoke("claude_add_account").catch(() => {}); break;
    case "crelog": closePop(); invoke("claude_relogin", { id: b.dataset.acc }).catch(() => {}); break;
    case "crm": {
      // deux clics pour retirer
      if (!b.classList.contains("armed")) { b.classList.add("armed"); b.title = T("Cliquer encore pour retirer", "Click again to remove"); clearTimeout(b._t); b._t = setTimeout(() => b.isConnected && b.classList.remove("armed"), 3000); break; }
      invoke("claude_remove_account", { id: b.dataset.acc }).then(refreshClaude).catch(() => {});
      break;
    }
  }
});
$("pop").addEventListener("contextmenu", (e) => {
  e.preventDefault();
  const b = e.target.closest(".ti");
  if (!b) return;
  e.stopPropagation();
  clearTimeout(trayT);
  // le panneau reste ouvert derrière le menu de l'appli (comme Windows) : il se fermera
  // au prochain clic ailleurs. On ignore le « premier plan perdu » que provoque ce menu.
  trayClick(b, "right");
});
$("pop").addEventListener("animationend", () => sendRects());
$("pop").addEventListener("auxclick", (e) => {
  const b = e.target.closest(".ti");
  if (b && e.button === 1) { e.preventDefault(); trayClick(b, "middle"); closePop(); }
});
document.addEventListener("pointerdown", (e) => {
  if (!S.pop) return;
  if (e.target.closest("#pop") || (S.pop.anchor && S.pop.anchor.contains && S.pop.anchor.contains(e.target))) return;
  if (e.target.closest("#edit")) return;
  closePop();
}, true);

function pinApp(path, pin) {
  markDirty();
  return invoke("bar_pin", { path, pin, before: null }).then((p) => {
    if (!Array.isArray(p)) return;
    S.pins = p;
    if (!pin) S.p.items = S.p.items.filter((i) => i !== "pin:" + keyOf(path));
    render();
    savePrefs();
  }).catch(() => {});
}

/* Zones cliquables au-dessus de la bande (le reste laisse passer la souris vers les fenêtres). */
function sendRects() {
  const rects = [];
  for (const id of ["pop", "peek", "edit"]) {
    const el = $(id);
    if (el.classList.contains("hide")) continue;
    // offset* : la vraie place, sans l'animation d'ouverture (un rectangle mesuré à son 1er instant
    // laissait passer les clics sur le haut et les bords du menu)
    const o = el.offsetParent, ob = o ? o.getBoundingClientRect() : { left: 0, top: 0 };
    rects.push({ x: ob.left + el.offsetLeft, y: ob.top + el.offsetTop, w: el.offsetWidth, h: el.offsetHeight, zone: 1 });
  }
  if (DRAG.on) rects.push({ x: 0, y: 0, w: innerWidth, h: innerHeight, zone: 2 }); // valable bouton enfoncé seulement
  invoke("bar_rects", { rects }).catch(() => {});
}

/* ====================== recherche (applis, réglages, web) ====================== */

const SR = { apps: null, sel: 0, list: [], q: "", exes: [], exeQ: "" };
// programmes trouvés sur les disques (jeux hors Steam, portables…), cherchés côté Rust
let exeT = 0;
function searchExes(q) {
  clearTimeout(exeT);
  if (!q) { SR.exes = []; SR.exeQ = ""; return; }
  if (q === SR.exeQ) return;
  exeT = setTimeout(() => {
    invoke("bar_find_exe", { q }).then((r) => {
      if (norm(SR.q.trim()) !== q) return;
      SR.exes = Array.isArray(r) ? r : []; SR.exeQ = q;
      if (S.pop && S.pop.kind === "search") searchRender();
    }).catch(() => {});
  }, 120);
}
const SETTINGS_PAGES = [
  ["network-wifi", "Wi-Fi", "Wi-Fi"], ["bluetooth", "Bluetooth et appareils", "Bluetooth & devices"], ["display", "Écran, luminosité", "Display, brightness"],
  ["sound", "Son", "Sound"], ["notifications", "Notifications", "Notifications"], ["powersleep", "Alimentation et mise en veille", "Power & sleep"],
  ["batterysaver", "Batterie", "Battery"], ["storagesense", "Stockage", "Storage"], ["personalization-background", "Arrière-plan, fond d'écran", "Background, wallpaper"],
  ["colors", "Couleurs, mode sombre", "Colors, dark mode"], ["taskbar", "Barre des tâches (Windows)", "Taskbar (Windows)"], ["appsfeatures", "Applications installées, désinstaller", "Installed apps, uninstall"],
  ["defaultapps", "Applications par défaut", "Default apps"], ["startupapps", "Applications au démarrage", "Startup apps"], ["printers", "Imprimantes et scanners", "Printers & scanners"],
  ["mousetouchpad", "Souris", "Mouse"], ["typing", "Saisie, clavier", "Typing, keyboard"], ["dateandtime", "Date et heure", "Date & time"],
  ["regionlanguage", "Langue et région", "Language & region"], ["windowsupdate", "Windows Update, mises à jour", "Windows Update"], ["privacy", "Confidentialité et sécurité", "Privacy & security"],
  ["windowsdefender", "Sécurité Windows, antivirus", "Windows Security, antivirus"], ["network-vpn", "VPN", "VPN"], ["network-ethernet", "Ethernet", "Ethernet"],
  ["network-airplanemode", "Mode avion", "Airplane mode"], ["nightlight", "Éclairage nocturne", "Night light"], ["gaming-gamemode", "Mode jeu", "Game mode"],
  ["about", "Informations système", "About this PC"], ["signinoptions", "Options de connexion", "Sign-in options"], ["multitasking", "Multitâche", "Multitasking"],
  ["clipboard", "Presse-papiers", "Clipboard"], ["project", "Projeter sur cet écran", "Projecting to this PC"], ["easeofaccess", "Accessibilité", "Accessibility"],
  ["recovery", "Récupération", "Recovery"], ["troubleshoot", "Résolution des problèmes", "Troubleshoot"], ["apps-volume", "Mélangeur de volume", "Volume mixer"],
];
const norm = (s) => String(s || "").toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");
function score(name, q) {
  const n = norm(name);
  if (!q) return 0;
  if (n === q) return 120;
  if (n.startsWith(q)) return 100 - Math.min(20, n.length - q.length) / 2;
  const words = n.split(/[\s\-_.(),]+/).filter(Boolean);
  if (words.some((w) => w.startsWith(q))) return 80;
  if (q.length >= 2 && words.map((w) => w[0]).join("").startsWith(q)) return 65; // initiales : « vsc » → Visual Studio Code
  const i = n.indexOf(q);
  if (i >= 0) return 50 - Math.min(10, i);
  let k = 0; // lettres dans l'ordre
  for (const c of n) if (c === q[k]) k++;
  return k === q.length && q.length >= 3 ? 15 : 0;
}
function recentApps() { try { return JSON.parse(localStorage.getItem("bar-recent") || "[]"); } catch { return []; } }
function pushRecent(path) {
  try {
    const r = recentApps().filter((p) => p !== path);
    r.unshift(path);
    localStorage.setItem("bar-recent", JSON.stringify(r.slice(0, 12)));
  } catch {}
}
function searchOpen() {
  const inp = $("sq");
  SR.q = ""; SR.sel = 0;
  invoke("bar_focus", { on: true }).catch(() => {}).finally(() => setTimeout(() => inp.isConnected && inp.focus(), 30));
  inp.addEventListener("input", () => { SR.q = inp.value; SR.sel = 0; searchRender(); });
  inp.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const n = SR.list.length;
      if (n) SR.sel = (SR.sel + (e.key === "ArrowDown" ? 1 : n - 1)) % n;
      searchRender(true);
    } else if (e.key === "Enter") {
      e.preventDefault();
      searchRun(SR.list[SR.sel]);
    } else if (e.key === "Escape") {
      e.stopPropagation();
      closePop();
    }
  });
  // la liste des applis est rechargée à chaque ouverture (le serveur la garde 2 min en cache)
  invoke("bar_apps").then((a) => { SR.apps = Array.isArray(a) ? a : []; if (S.pop && S.pop.kind === "search") searchRender(); }).catch(() => { if (!SR.apps) SR.apps = []; });
  searchRender();
}
function searchRender(keepList) {
  const box = $("sres");
  if (!box) return;
  const q = norm(SR.q.trim());
  if (!keepList) {
    const out = [];
    const apps = SR.apps || [];
    if (!q) {
      // récents : applis du menu Démarrer, ou programmes lancés depuis la recherche (chemin d'un .exe)
      const rec = recentApps().map((p) => apps.find((a) => a.path === p) || (/^[a-z]:\\.+\.exe$/i.test(p) ? { name: ((S.icons[keyOf(p)] || {}).name) || p.split("\\").pop().replace(/\.exe$/i, ""), path: p } : null)).filter(Boolean);
      for (const a of rec.slice(0, 8)) out.push({ t: "app", name: a.name, path: a.path });
    } else {
      const found = apps.map((a) => [score(a.name, q), a]).filter((x) => x[0] > 0).sort((a, b) => b[0] - a[0]).slice(0, 7);
      found.forEach(([, a]) => out.push({ t: "app", name: a.name, path: a.path }));
      // programmes des disques absents du menu Démarrer (même nom qu'une appli trouvée : ignoré)
      searchExes(q);
      const names = new Set(found.map(([, a]) => norm(a.name)));
      if (SR.exeQ === q) for (const x of SR.exes) {
        if (out.length >= 10 || names.has(norm(x.name))) continue;
        names.add(norm(x.name));
        out.push({ t: "exe", name: x.name, path: x.path, dir: x.dir });
      }
      // pas de lettres éparses pour les réglages
      SETTINGS_PAGES.map((p) => [Math.max(score(p[1], q), score(p[2], q)), p]).filter((x) => x[0] >= 40).sort((a, b) => b[0] - a[0]).slice(0, 3)
        .forEach(([, p]) => out.push({ t: "set", name: T(p[1], p[2]), path: "ms-settings:" + p[0] }));
      out.push({ t: "web", name: T("Rechercher « ", "Search the web for “") + SR.q.trim() + T(" » sur le web", "”"), q: SR.q.trim() });
    }
    out.push({ t: "win", name: q ? T("Rechercher dans Windows (fichiers…)", "Search in Windows (files…)") : T("Recherche Windows (fichiers, documents…)", "Windows Search (files, documents…)") });
    SR.list = out;
  }
  const label = { app: T("Appli", "App"), exe: T("Programme", "Program"), set: T("Paramètre", "Setting"), web: "Web", win: "Windows" };
  let html = !q && SR.list.length > 1 ? `<div class="sh">${T("Récents", "Recent")}</div>` : "";
  if (q && SR.apps === null) html += `<div class="sub">…</div>`;
  html += SR.list.map((r, i) => {
    const ic = r.t === "app" || r.t === "exe" ? (S.icons[keyOf(r.path)] || {}).icon : null;
    const icon = ic ? `<img src="${ic}" alt="">` : r.t === "set" ? SVG.gear : r.t === "app" || r.t === "exe" ? SVG.win : SVG.search;
    const sub = r.t === "exe" ? `<small>${esc(r.dir)}</small>` : "";
    return `<button class="mi sr${i === SR.sel ? " sel" : ""}" data-i="${i}"${r.t === "exe" ? ` title="${esc(r.path)}"` : ""}>${icon}<span class="tx">${esc(r.name)}${sub}</span><span class="k">${label[r.t]}</span></button>`;
  }).join("");
  box.innerHTML = html;
  for (const r of SR.list) if (r.t === "app" || r.t === "exe") searchIcon(r.path);
  const sel = box.querySelector(".sel");
  if (sel) sel.scrollIntoView({ block: "nearest" });
  placePop();
}
const SR_PENDING = new Set();
function searchIcon(path) {
  const k = keyOf(path);
  if (S.icons[k] || SR_PENDING.has(k)) return;
  SR_PENDING.add(k);
  invoke("bar_icon", { exe: path, id: null }).then((v) => {
    if (v) { S.icons[k] = v; if (S.pop && S.pop.kind === "search") searchRender(true); }
  }).catch(() => {});
}
function searchRun(r) {
  if (!r) return;
  if (r.t === "app" || r.t === "exe") { pushRecent(r.path); launch(r.path); }
  else if (r.t === "set") launch(r.path);
  else if (r.t === "web") launch("https://www.google.com/search?q=" + encodeURIComponent(r.q));
  else { closePop(); invoke("bar_key", { which: "search" }); }
}
$("pop").addEventListener("click", (e) => {
  const b = e.target.closest(".sr");
  if (b && S.pop && S.pop.kind === "search") { e.stopPropagation(); searchRun(SR.list[+b.dataset.i]); }
}, true);

/* ====================== info-bulles ====================== */

let tipT = 0, tipEl = null, tipLast = 0;
function hideTip() {
  clearTimeout(tipT);
  const t = $("tip");
  if (t.classList.contains("on")) tipLast = Date.now();
  tipEl = null;
  t.classList.remove("on");
}
function showTip(el) {
  const text = el.dataset.tip;
  if (!text || !el.isConnected || editing() || DRAG.on || PK.key) return;
  const t = $("tip");
  t.textContent = text;
  const r = el.getBoundingClientRect();
  const w = t.offsetWidth;
  t.style.left = clamp(r.left + r.width / 2 - w / 2, 6, innerWidth - w - 6) + "px";
  t.style.top = r.top - t.offsetHeight - 12 + "px";
  t.classList.add("on");
}
document.addEventListener("pointerover", (e) => {
  const el = e.target.closest("[data-tip]");
  if (el === tipEl) return;
  hideTip();
  if (!el || (S.pop && S.pop.anchor === el)) return;
  if (el.classList.contains("app") && el.classList.contains("run") && S.p.previews) return; // l'aperçu suffit
  tipEl = el;
  tipT = setTimeout(() => showTip(el), Date.now() - tipLast < 400 ? 0 : 550);
});
document.addEventListener("pointerout", (e) => { if (!e.relatedTarget) hideTip(); });
document.addEventListener("pointerdown", hideTip, true);
document.addEventListener("wheel", hideTip, { passive: true, capture: true });

/* ====================== icônes de notification ====================== */

let trayT = 0;
let trayGrace = 0, trayMenu = false;
function trayClick(btn, button) {
  trayGrace = Date.now() + 1500;
  trayMenu = button === "right";
  const r = btn.getBoundingClientRect();
  invoke("bar_tray_click", { key: btn.dataset.tk, button, x: r.left + r.width / 2, y: r.top + r.height / 2 }).catch(() => {});
}
function renderTray() {
  const n = (S.tray || []).length;
  for (const e of elsOf("tray")) e.querySelector(".cnt").textContent = n ? String(n) : "";
  if (S.pop && S.pop.kind === "tray") softPop();
}

/* ====================== système : CPU, RAM, température, réseau ====================== */

const HIST = [];
const fmtGo = (b) => (b / 1073741824).toFixed(1).replace(".", FR ? "," : ".") + (FR ? " Go" : " GB");
function rate(bps) {
  const u = FR ? ["o/s", "Ko/s", "Mo/s", "Go/s"] : ["B/s", "KB/s", "MB/s", "GB/s"];
  let i = 0;
  while (bps >= 1000 && i < 3) { bps /= 1024; i++; }
  return (bps >= 100 || i === 0 ? Math.round(bps) : bps.toFixed(1).replace(".", FR ? "," : ".")) + " " + u[i];
}
// anneau : valeur 0–1, couleur, texte au centre
function ring(size, stroke, v, col, label) {
  const r = (size - stroke) / 2, c = 2 * Math.PI * r;
  return `<span class="gauge" style="width:${size}px;height:${size}px"><svg class="ring" width="${size}" height="${size}"><circle class="tr" cx="${size / 2}" cy="${size / 2}" r="${r}" fill="none" stroke-width="${stroke}"/><circle class="v" cx="${size / 2}" cy="${size / 2}" r="${r}" fill="none" stroke="${col}" stroke-width="${stroke}" stroke-linecap="round" stroke-dasharray="${c}" stroke-dashoffset="${c * (1 - clamp(v, 0, 1))}"/></svg><b>${label}</b></span>`;
}
const tempCol = (t) => (t >= 85 ? "#ff453a" : t >= 70 ? "#ff9f0a" : t >= 55 ? "#ffd60a" : "#30d158");
const loadCol = (v) => (v >= 90 ? "#ff453a" : v >= 70 ? "#ff9f0a" : "#fff");
function bar(label, v, cls = "") {
  return `<span class="br"><i>${label}</i><span class="tb ${cls}${v >= 90 ? " full" : v >= 75 ? " hot" : ""}"><s style="width:${v == null ? 0 : clamp(v, 2, 100)}%"></s></span><b>${v == null ? "–" : Math.round(v) + "%"}</b></span>`;
}
function ramPct() { const r = S.sys; return r && r.ram_total ? (r.ram_used / r.ram_total) * 100 : null; }

function renderSysWidgets() {
  const r = S.sys || {};
  const cpu = r.cpu != null ? r.cpu : null, ram = ramPct();
  const ih = ihPx();
  const rs = Math.round(clamp(ih - 8, 28, 46));
  for (const el of elsOf("temp")) {
    const t = S.temp;
    const g = t != null ? ring(rs, 3.5, (t - 20) / 80, tempCol(t), `${Math.round(t)}<small>°</small>`) : ring(rs, 3.5, (cpu || 0) / 100, loadCol(cpu || 0), cpu == null ? "–" : `${Math.round(cpu)}<small>%</small>`);
    const bars = S.p.variants.temp === "ring" ? "" : `<span class="bars">${bar("CPU", cpu)}${bar("RAM", ram, "ram")}</span>`;
    setHTML(el, g + bars);
    el.dataset.tip = (t != null ? `${T("Température", "Temperature")} ${t.toFixed(0)} °C\n` : T("Température indisponible sur ce PC (affiche le CPU)\n", "Temperature unavailable on this PC (showing CPU)\n")) + `CPU ${cpu == null ? "–" : Math.round(cpu) + " %"} · RAM ${r.ram_total ? fmtGo(r.ram_used) + " / " + fmtGo(r.ram_total) : "–"}`;
  }
  for (const el of elsOf("cpu")) { setHTML(el, ring(rs, 3.5, (cpu || 0) / 100, loadCol(cpu || 0), cpu == null ? "–" : Math.round(cpu) + "<small>%</small>") + `<span class="stk"><b>CPU</b><span>${T("charge", "load")}</span></span>`); el.dataset.tip = `CPU ${cpu == null ? "–" : Math.round(cpu) + " %"}`; }
  for (const el of elsOf("ram")) { setHTML(el, ring(rs, 3.5, (ram || 0) / 100, "#64d2ff", ram == null ? "–" : Math.round(ram) + "<small>%</small>") + `<span class="stk"><b>RAM</b><span>${r.ram_total ? fmtGo(r.ram_used) : "–"}</span></span>`); el.dataset.tip = `RAM ${r.ram_total ? fmtGo(r.ram_used) + " / " + fmtGo(r.ram_total) : "–"}`; }
  for (const el of elsOf("sysgraph")) {
    if (!el.querySelector("canvas")) setHTML(el, `<canvas class="spark" width="172" height="64"></canvas><span class="stk r"><b class="c"></b><span class="m"></span></span>`);
    el.querySelector(".c").textContent = cpu == null ? "–" : Math.round(cpu) + "%";
    el.querySelector(".m").textContent = ram == null ? "–" : "RAM " + Math.round(ram) + "%";
    graph(el.querySelector("canvas"), 30);
  }
  for (const el of elsOf("net")) {
    setHTML(el, `<span class="stk"><b><i>↓</i>${S.rx || "–"}</b><b><i>↑</i>${S.tx || "–"}</b></span>`);
    el.dataset.tip = T("Réseau : reçu / envoyé", "Network: down / up");
  }
  if (S.pop && S.pop.kind === "sys") updateSysPop();
}
function setHTML(el, html) {
  const x = el.querySelector(":scope > .x");
  if (el.dataset.h === html) return;
  el.dataset.h = html;
  el.innerHTML = html;
  if (x) el.appendChild(x);
}
function graph(cv, n) {
  if (!cv) return;
  const x = cv.getContext("2d"), W = cv.width, H = cv.height;
  x.clearRect(0, 0, W, H);
  const pts = HIST.slice(-n);
  if (pts.length < 2) return;
  const step = W / (n - 1), off = (n - pts.length) * step;
  const col = getComputedStyle(document.documentElement).getPropertyValue("--accent").trim() || "#ff375f";
  const line = (key, c, area) => {
    x.beginPath();
    pts.forEach((p, i) => { const px = off + i * step, py = H - 3 - ((p[key] || 0) / 100) * (H - 6); i ? x.lineTo(px, py) : x.moveTo(px, py); });
    x.strokeStyle = c; x.lineWidth = W > 300 ? 3 : 2.6; x.lineJoin = "round"; x.lineCap = "round"; x.stroke();
    if (area) {
      x.lineTo(off + (pts.length - 1) * step, H); x.lineTo(off, H); x.closePath();
      const g = x.createLinearGradient(0, 0, 0, H); g.addColorStop(0, col + "77"); g.addColorStop(1, col + "00");
      x.fillStyle = g; x.fill();
    }
  };
  line("ram", "rgba(100,210,255,.7)", false);
  line("cpu", col, true);
}
function updateSysPop() {
  const r = S.sys; if (!r) return;
  const set = (id, t) => { const e = $(id); if (e) e.textContent = t; };
  set("p-cpu", r.cpu != null ? Math.round(r.cpu) + " %" : "–");
  set("p-ram", r.ram_total ? `${fmtGo(r.ram_used)} / ${fmtGo(r.ram_total)}` : "–");
  set("p-temp", S.temp != null ? Math.round(S.temp) + " °C" : "—");
  set("p-net", S.rx ? `↓ ${S.rx}  ↑ ${S.tx}` : "–");
  graph($("bigspark"), 60);
}
async function sampleSys() {
  let r;
  try { r = await invoke("bar_sys"); } catch { return; }
  if (!r) return;
  const now = performance.now();
  if (S.sys && S.sys.net_rx != null && r.net_rx != null && r.net_rx >= S.sys.net_rx) {
    const dt = (now - S.sysAt) / 1000;
    if (dt > 0.3) { S.rx = rate((r.net_rx - S.sys.net_rx) / dt); S.tx = rate((r.net_tx - S.sys.net_tx) / dt); }
  }
  S.sysAt = now;
  S.sys = r;
  if (r.cpu != null) { HIST.push({ cpu: r.cpu, ram: ramPct() }); if (HIST.length > 60) HIST.shift(); }
  if (has("temp") || (S.pop && S.pop.kind === "sys")) { try { const t = await invoke("bar_temp"); S.temp = typeof t === "number" ? t : null; } catch {} }
  renderSysWidgets();
}
let sysTimer = 0;
function sysLoop() {
  clearTimeout(sysTimer);
  // aucune mesure quand la barre est rangée ou qu'aucun widget n'en a besoin
  if (document.hidden || $("bar").classList.contains("tucked")) return;
  const need = ["temp", "cpu", "ram", "sysgraph", "net"].some(has) || (S.pop && S.pop.kind === "sys");
  if (!need) return;
  sampleSys();
  sysTimer = setTimeout(sysLoop, S.pop && S.pop.kind === "sys" ? 1000 : 3000);
}
document.addEventListener("visibilitychange", sysLoop);

/* ====================== musique ====================== */

const ARTS = {};
function curMedia() {
  return S.medias.find((m) => m.playing) || S.medias.find((m) => m.current) || S.medias[0] || null;
}
function renderMedia() {
  const m = curMedia();
  for (const el of elsOf("media")) {
    el.classList.toggle("hide", !m && !editing());
    if (!m) continue;
    if (m.art === undefined && !m.art_key) delete ARTS[m.id];
    el.querySelector(".mt").textContent = m.title;
    el.querySelector(".ma").textContent = m.artist || m.app || "";
    el.dataset.tip = `${m.title}${m.artist ? " — " + m.artist : ""}`;
    const art = m.art !== undefined ? m.art : (m.art_key && ARTS[m.id] && ARTS[m.id].art) || "";
    el.querySelector(".art").style.backgroundImage = art ? `url("${art}")` : "";
    el.classList.toggle("playing", !!m.playing);
    el.querySelector("[data-act=mplay]").innerHTML = m.playing ? SVG.pause : SVG.play;
  }
  if (m && m.art === undefined && m.art_key && (!ARTS[m.id] || (ARTS[m.id].key !== m.art_key && ARTS[m.id].loading !== m.art_key))) {
    ARTS[m.id] = { ...(ARTS[m.id] || {}), loading: m.art_key };
    invoke("media_art", { id: m.id }).then((r) => {
      if (r) { ARTS[m.id] = { key: r.key, art: r.art }; }
      else { delete ARTS[m.id]; }
      renderMedia();
    }).catch(() => { if (ARTS[m.id]) ARTS[m.id].loading = 0; });
  }
}
function mediaAct(act) {
  const m = curMedia();
  if (!m) return;
  const v = S.p.variants.media;
  if (act === "mopen" && v === "mini") act = "mplay";
  if (act === "mopen") { invoke("media_open", { id: m.id, app: m.app || "" }).catch(() => {}); return; }
  if (act === "mplay") { m.playing = !m.playing; renderMedia(); }
  const a = { mprev: "prev", mnext: "next", mplay: "play_pause" }[act];
  if (a) invoke("media_control", { id: m.id, action: a }).catch(() => {});
}

/* ====================== Claude, iPhone ====================== */

function resetIn(at) {
  const t = typeof at === "number" ? at * (at < 1e12 ? 1000 : 1) : Date.parse(at);
  const min = Math.max(0, Math.round((t - Date.now()) / 60000));
  if (!isFinite(min)) return "";
  if (min < 60) return T(`reset dans ${min} min`, `resets in ${min} min`);
  const h = Math.floor(min / 60);
  if (h < 24) return T(`reset dans ${h} h ${String(min % 60).padStart(2, "0")}`, `resets in ${h}h ${String(min % 60).padStart(2, "0")}`);
  return T(`reset dans ${Math.round(h / 24)} j`, `resets in ${Math.round(h / 24)} d`);
}
// plusieurs comptes Claude : S.claudeAcc = [{id, email, name, plan, usage}], on en affiche un (flèches ‹ ›)
const CL_COLORS = [["#e9825a", "#c8562f"], ["#8e7cff", "#5b45d6"], ["#3fb6ff", "#1f78d1"], ["#4cd27a", "#22984a"]];
function clIdx() {
  const n = (S.claudeAcc || []).length;
  let i = 0;
  try { i = +localStorage.getItem("bar-claude-acc") || 0; } catch {}
  return n ? ((i % n) + n) % n : 0;
}
function clSwitch(d) {
  const n = (S.claudeAcc || []).length;
  if (n < 2) return;
  try { localStorage.setItem("bar-claude-acc", String((clIdx() + d + n) % n)); } catch {}
  S.claude = S.claudeAcc[clIdx()].usage || null;
  renderClaude();
  if (S.pop && S.pop.kind === "claude") renderPop();
}
function clLabel(a, i) {
  if (!a) return "";
  const n = (a.name || "").split(/\s+/)[0] || (a.email || "").split("@")[0];
  return n || T(`Compte ${i + 1}`, `Account ${i + 1}`);
}
// jour du reset hebdo, en clair : « sam. », et l'heure
function resetDay(at) {
  const t = typeof at === "number" ? at * (at < 1e12 ? 1000 : 1) : Date.parse(at);
  if (!isFinite(t)) return null;
  const d = new Date(t);
  return {
    day: d.toLocaleDateString(BAR_FR ? "fr-FR" : "en-GB", { weekday: "short" }).replace(/\.$/, ""),
    long: d.toLocaleDateString(BAR_FR ? "fr-FR" : "en-GB", { weekday: "long", day: "numeric", month: "short" }),
    hour: d.toLocaleTimeString(BAR_FR ? "fr-FR" : "en-GB", { hour: "2-digit", minute: "2-digit" }),
    t,
  };
}
function clLogo(i) {
  const c = CL_COLORS[i % CL_COLORS.length];
  const multi = (S.claudeAcc || []).length > 1;
  return `<span class="logo" style="background:linear-gradient(160deg,${c[0]},${c[1]})">${SVG.claude}${multi ? `<i class="num">${i + 1}</i>` : ""}</span>`;
}
function renderClaude() {
  const accs = S.claudeAcc || [];
  const i = clIdx(), a = accs[i];
  const qs = S.claude || [];
  const five = qs.find((q) => q.key === "five_hour"), week = qs.find((q) => q.key === "seven_day");
  const rd = week && week.resets_at ? resetDay(week.resets_at) : null;
  const multi = accs.length > 1;
  for (const el of elsOf("claude")) {
    el.classList.toggle("off", !five && !week);
    el.classList.toggle("multi", multi);
    setHTML(el, (multi ? `<button class="carr" data-act="cprev" aria-label="${T("Compte précédent", "Previous account")}">${SVG.chevL}</button>` : "")
      + clLogo(i)
      + `<span class="bars">${bar(T("Sess.", "Sess."), five ? five.pct : null)}${bar(T("Sem.", "Week"), week ? week.pct : null)}</span>`
      + (rd ? `<span class="cday"><i>reset</i><b>${esc(rd.day)}</b></span>` : "")
      + (multi ? `<button class="carr" data-act="cnext" aria-label="${T("Compte suivant", "Next account")}">${SVG.chevR}</button>` : ""));
    const who = a ? `${clLabel(a, i)}${a.email ? " · " + a.email : ""}` : "";
    el.dataset.tip = !five && !week ? T("Claude : pas de données (connecte-toi à Claude Code)", "Claude: no data (sign in to Claude Code)")
      : [who, five ? `${T("Session", "Session")} ${Math.round(five.pct)} %${five.resets_at ? " · " + resetIn(five.resets_at) : ""}` : "", week ? `${T("Semaine", "Week")} ${Math.round(week.pct)} %${rd ? " · reset " + rd.long + " " + rd.hour : ""}` : "", multi ? T("Flèches : changer de compte", "Arrows: switch account") : ""].filter(Boolean).join("\n");
  }
}
async function refreshClaude() {
  if (!has("claude") && !(S.pop && S.pop.kind === "claude")) return;
  try {
    const r = await invoke("claude_accounts");
    // deux entrées connectées au même compte : on n'en garde qu'une, l'autre est signalée dans le panneau
    S.claudeAcc = Array.isArray(r) ? r.filter((a) => !a.same_as) : null;
    S.claudeDup = Array.isArray(r) ? r.filter((a) => a.same_as) : [];
  } catch { S.claudeAcc = null; }
  if (!S.claudeAcc) {
    // ancienne commande (un seul compte)
    try { const u = await invoke("claude_usage"); S.claudeAcc = Array.isArray(u) ? [{ id: "main", usage: u }] : []; } catch { S.claudeAcc = []; }
  }
  const a = S.claudeAcc[clIdx()];
  S.claude = a && Array.isArray(a.usage) ? a.usage : null;
  renderClaude();
  if (S.pop && S.pop.kind === "claude") renderPop();
}
function renderPhone() {
  const p = S.phone;
  const live = !!(p && p.connected && p.battery != null);
  for (const el of elsOf("phone")) {
    el.classList.toggle("off", !live);
    if (!live) {
      el.dataset.tip = p && p.error ? p.error : T("iPhone non branché", "iPhone not connected");
      setHTML(el, `${SVG.phone}<b>—</b>`);
      continue;
    }
    const b = clamp(p.battery, 0, 100);
    const col = p.charging ? "#30d158" : b <= 20 ? "#ff453a" : "currentColor";
    el.dataset.tip = `${p.name || "iPhone"} · ${b} %${p.charging ? T(" · en charge", " · charging") : ""}`;
    setHTML(el, `${SVG.phone}<svg class="bat" viewBox="0 0 26 13"><rect x=".75" y=".75" width="21.5" height="11.5" rx="3.4" fill="none" stroke="currentColor" stroke-opacity=".5" stroke-width="1.2"/><rect x="2.4" y="2.4" width="${(18.2 * b) / 100}" height="8.2" rx="2" fill="${col}"/><path d="M23.6 4.6v3.8a1.9 1.9 0 0 0 0-3.8z" fill="currentColor" fill-opacity=".5"/></svg><b>${b}%</b>`);
  }
}

/* ====================== son ====================== */

async function refreshVol() {
  try {
    const m = await invoke("get_mixer");
    const d = (m.devices || []).find((x) => x.default) || (m.devices || [])[0];
    S.vol = d ? { id: d.id, volume: d.volume, muted: d.muted } : null;
    renderQuick();
    return m;
  } catch { return null; }
}
let volT = 0;
function volWheel(e) {
  if (!S.vol) return;
  S.vol.volume = clamp(Math.round((S.vol.volume + (e.deltaY < 0 ? 0.02 : -0.02)) * 50) / 50, 0, 1);
  S.vol.muted = false;
  renderQuick();
  clearTimeout(volT);
  volT = setTimeout(() => invoke("set_device_volume", { id: S.vol.id, volume: S.vol.volume, muted: false }).catch(() => {}), 40);
}
async function loadMixer() {
  const m = await refreshVol();
  const box = $("mix");
  if (!box || !m) return;
  const rows = [];
  for (const d of (m.devices || []).filter((x) => x.default)) rows.push(`<div class="vol"><span class="vi">${SVG.spk(d.volume, d.muted)}</span><span class="nm">${esc(d.name)}</span><input type="range" min="0" max="100" value="${Math.round(d.volume * 100)}" data-dev="${esc(d.id)}"><span class="pc">${Math.round(d.volume * 100)}</span></div>`);
  for (const a of m.apps || []) rows.push(`<div class="vol">${a.icon ? `<img src="${a.icon}">` : `<span class="vi">${SVG.spk(a.volume, a.muted)}</span>`}<span class="nm">${esc(a.name)}</span><input type="range" min="0" max="100" value="${Math.round(a.volume * 100)}" data-app="${esc(a.key)}"><span class="pc">${Math.round(a.volume * 100)}</span></div>`);
  box.innerHTML = rows.join("") || `<div class="sub">—</div>`;
  placePop();
}
$("pop").addEventListener("input", (e) => {
  const r = e.target.closest("input[type=range]");
  if (!r) return;
  const v = r.value / 100;
  r.nextElementSibling.textContent = r.value;
  if (r.dataset.dev) { invoke("set_device_volume", { id: r.dataset.dev, volume: v, muted: false }).catch(() => {}); if (S.vol) { S.vol.volume = v; renderQuick(); } }
  if (r.dataset.app) invoke("set_app_volume", { key: r.dataset.app, volume: v, muted: false }).catch(() => {});
});

/* ====================== réglages rapides (personnalisables) ====================== */

// chaque réglage : nom, clic gauche (act), page de paramètres (u) ; le clic droit ouvre son propre panneau
const QDEF = {
  wifi: { n: ["Wi-Fi", "Wi-Fi"], u: "ms-settings:network-wifi" },
  sound: { n: ["Son", "Sound"], u: "ms-settings:sound" },
  mic: { n: ["Micro", "Microphone"], u: "ms-settings:sound" },
  bt: { n: ["Bluetooth", "Bluetooth"], u: "ms-settings:bluetooth" },
  bright: { n: ["Luminosité", "Brightness"], u: "ms-settings:display" },
  dark: { n: ["Mode sombre", "Dark mode"], u: "ms-settings:colors" },
  vpn: { n: ["Mullvad VPN", "Mullvad VPN"], u: null },
  battery: { n: ["Batterie", "Battery"], u: "ms-settings:batterysaver" },
  night: { n: ["Éclairage nocturne", "Night light"], u: "ms-settings:nightlight" },
  airplane: { n: ["Mode avion", "Airplane mode"], u: "ms-settings:network-airplanemode" },
  cast: { n: ["Caster un écran", "Cast"], u: "ms-settings:connecteddevices", key: "cast" },
  project: { n: ["Projeter (2 écrans)", "Project (displays)"], u: "ms-settings:display", key: "project" },
  snip: { n: ["Capture d'écran", "Screenshot"], u: "ms-settings:printscreen", key: "snip" },
  focus: { n: ["Notifications", "Notifications"], u: "ms-settings:notifications", key: "notif" },
  hotspot: { n: ["Point d'accès mobile", "Mobile hotspot"], u: "ms-settings:network-mobilehotspot" },
  access: { n: ["Accessibilité", "Accessibility"], u: "ms-settings:easeofaccess" },
};
const Q_DEFAULT = ["wifi", "sound"];
const qi = (d, extra = "") => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"${extra}>${d}</svg>`;
const QSVG = {
  wifi: (lvl) => qi(`<path d="M2.5 9a14 14 0 0 1 19 0" opacity="${lvl >= 3 ? 1 : 0.28}"/><path d="M5.5 12.3a9.5 9.5 0 0 1 13 0" opacity="${lvl >= 2 ? 1 : 0.28}"/><path d="M8.6 15.6a5 5 0 0 1 6.8 0" opacity="${lvl >= 1 ? 1 : 0.28}"/><circle cx="12" cy="19" r="1.3" fill="currentColor" stroke="none"/>`, ' stroke-width="2"'),
  wifiOff: qi('<path d="M2.5 9a14 14 0 0 1 4-2.6M10 5.3a14 14 0 0 1 11.5 3.7M5.5 12.3a9.5 9.5 0 0 1 3-1.9M15.5 10.6a9.5 9.5 0 0 1 3 1.7M8.6 15.6a5 5 0 0 1 6.8 0M3 3l18 18"/><circle cx="12" cy="19" r="1.3" fill="currentColor" stroke="none"/>'),
  // réseau filaire : trois postes reliés (l'ancienne prise RJ45 ressemblait à une imprimante)
  eth: qi('<rect x="9" y="3" width="6" height="5" rx="1.2"/><rect x="3" y="16" width="6" height="5" rx="1.2"/><rect x="15" y="16" width="6" height="5" rx="1.2"/><path d="M12 8v4M6 16v-4h12v4"/>'),
  mic: qi('<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21"/>'),
  micOff: qi('<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21M3.5 3.5l17 17"/>'),
  bt: qi('<path d="m7 7 10 10-5 4V3l5 4L7 17"/>'),
  bright: qi('<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>'),
  dark: qi('<path d="M20 14.5A8.5 8.5 0 1 1 9.5 4a7 7 0 0 0 10.5 10.5z"/>'),
  vpn: qi('<path d="M12 3 4.5 6v5.5c0 4.6 3.2 8.3 7.5 9.5 4.3-1.2 7.5-4.9 7.5-9.5V6z"/>'),
  vpnOn: qi('<path d="M12 3 4.5 6v5.5c0 4.6 3.2 8.3 7.5 9.5 4.3-1.2 7.5-4.9 7.5-9.5V6z" fill="currentColor" fill-opacity=".25"/><path d="m8.8 12 2.3 2.3 4.2-4.6"/>'),
  battery: (pct, ch) => qi(`<rect x="2.5" y="7" width="17" height="10" rx="2.4"/><path d="M21.5 10.5v3"/><rect x="4.5" y="9" width="${Math.max(1, (13 * (pct || 0)) / 100).toFixed(1)}" height="6" rx="1" fill="currentColor" stroke="none"/>${ch ? '<path d="m11.5 8.5-2 3.5h3l-2 3.5" stroke="#000" stroke-width="1.4"/>' : ""}`),
  night: qi('<path d="M15 4.5a7.5 7.5 0 1 0 4.5 13.5A8 8 0 0 1 15 4.5z"/><path d="M19 3v3M17.5 4.5h3"/>'),
  airplane: qi('<path d="M10.5 3.8c0-.9.7-1.6 1.5-1.6s1.5.7 1.5 1.6V9l7 4v2l-7-2v4.5l2 1.5V21l-3.5-1L8.5 21v-2l2-1.5V13l-7 2v-2l7-4z"/>'),
  cast: qi('<path d="M3 16a5 5 0 0 1 5 5M3 12a9 9 0 0 1 9 9M3 8V6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-3"/><circle cx="3.6" cy="20.4" r=".6" fill="currentColor"/>'),
  project: qi('<rect x="2.5" y="5" width="10" height="7.5" rx="1.5"/><rect x="11.5" y="11.5" width="10" height="7.5" rx="1.5"/>'),
  snip: qi('<circle cx="6.5" cy="17.5" r="2.5"/><circle cx="17.5" cy="17.5" r="2.5"/><path d="M8.5 16 18 4M15.5 16 6 4"/>'),
  focus: qi('<path d="M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 2h-15z"/><path d="M10 21h4"/>'),
  hotspot: qi('<circle cx="12" cy="12" r="1.8"/><path d="M8.5 15.5a5 5 0 0 1 0-7M15.5 8.5a5 5 0 0 1 0 7M5.6 18.4a9 9 0 0 1 0-12.8M18.4 5.6a9 9 0 0 1 0 12.8"/>'),
  access: qi('<circle cx="12" cy="4.5" r="1.7"/><path d="M5 8.5l7 1.5 7-1.5M12 10v5l-3.5 6M12 15l3.5 6"/>'),
  lock: qi('<rect x="5.5" y="10.5" width="13" height="9.5" rx="2"/><path d="M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5"/>'),
  chev: qi('<path d="m9 6 6 6-6 6"/>'),
  up: qi('<path d="m6 15 6-6 6 6"/>'),
  down: qi('<path d="m6 9 6 6 6-6"/>'),
};
S.qs = null; // état : Wi-Fi, Bluetooth, micro, mode sombre, batterie (quick_state)
S.vpn = null; // état de Mullvad (mullvad_status)
const quickList = () => (Array.isArray(S.p.quick) ? S.p.quick.filter((q) => QDEF[q]) : Q_DEFAULT.slice());
const usesQuick = (q) => has("quick") && quickList().includes(q);
const usesVpn = () => usesQuick("vpn") || has("mullvad");
const wifiLvl = (s) => (s == null ? 3 : s >= 66 ? 3 : s >= 33 ? 2 : 1);
// drapeaux Twemoji (ui/flags) : Windows n'a pas de glyphes pour les drapeaux emoji
const flag = (cc) => (cc && /^[a-z]{2}$/i.test(cc) ? `<img class="flag" src="flags/${cc.toLowerCase()}.svg" alt="" draggable="false">` : `<span class="flag">🌐</span>`);
// « Microphone (Logitech PRO X Gaming Headset) » → « Logitech PRO X Gaming Headset »
const micName = (m) => (m && m.name ? m.name.replace(/^(microphone|micro|mikrofon|micrófono|microfono|réseau de microphones|microphone array)\s*\((.+)\)$/i, "$2").trim() : "");
const vpnOn = () => S.vpn && (S.vpn.state === "connected" || S.vpn.state === "connecting");
// pays affiché : celui du serveur réellement utilisé (« se-got-wg-001 »), sinon le pays choisi
const vpnCC = (v) => (v && v.relay && /^[a-z]{2}-/i.test(v.relay) ? v.relay.slice(0, 2) : ((v && v.location) || {}).country);
// vraie icône de Mullvad, extraite de « Mullvad VPN.exe » ; pastille verte connecté, jaune en connexion
let MV_ICON;
function mvIcon() {
  const v = S.vpn;
  if (v && v.app && MV_ICON === undefined) {
    MV_ICON = null;
    invoke("bar_icon", { exe: v.app, id: null }).then((r) => { MV_ICON = (r && r.icon) || null; if (MV_ICON) renderQuick(); }).catch(() => {});
  }
  if (!MV_ICON) return vpnOn() ? QSVG.vpnOn : QSVG.vpn;
  const st = !v ? "" : v.state === "connected" ? "ok" : v.state === "connecting" || v.state === "disconnecting" ? "wait" : "";
  return `<span class="mvi ${st}"><img src="${MV_ICON}" alt="" draggable="false"><i></i></span>`;
}

function chipFor(q) {
  const s = S.qs || {};
  let n = T(...QDEF[q].n);
  let svg = QSVG[q], cls = "", tip = n;
  switch (q) {
    case "wifi": {
      const w = s.wifi || {};
      if (s.eth && !w.ssid) { svg = QSVG.eth; tip = T("Ethernet connecté", "Ethernet connected"); }
      else if (w.on === false) { svg = QSVG.wifiOff; cls = "off"; tip = T("Wi-Fi désactivé", "Wi-Fi off"); }
      else { svg = QSVG.wifi(w.ssid ? wifiLvl(w.signal) : 0); tip = w.ssid ? `${w.ssid} · ${w.signal ?? "?"} %` : T("Wi-Fi : non connecté", "Wi-Fi: not connected"); }
      tip += T("\nClic : paramètres rapides · clic droit : réseaux", "\nClick: quick settings · right-click: networks");
      break;
    }
    case "sound": {
      const v = S.vol;
      svg = SVG.spk(v ? v.volume : 0.5, v && v.muted);
      tip = T("Son", "Sound") + (v ? ` · ${Math.round(v.volume * 100)} %` : "") + T("\nMolette : volume · clic droit : volume des applis", "\nWheel: volume · right-click: app volumes");
      break;
    }
    case "mic": {
      const m = s.mic;
      n = micName(m) || n;
      svg = m && m.muted ? QSVG.micOff : QSVG.mic;
      cls = m && m.muted ? "off" : "";
      tip = m ? `${n} · ${m.muted ? T("coupé", "muted") : Math.round(m.volume * 100) + " %"}` : n;
      tip += T("\nClic : couper/rétablir · clic droit : volume", "\nClick: mute/unmute · right-click: volume");
      break;
    }
    case "bt": cls = s.bt && s.bt.on ? "on" : "off"; tip = `${n} · ${s.bt == null || s.bt.on == null ? T("absent", "unavailable") : s.bt.on ? T("activé", "on") : T("désactivé", "off")}` + T("\nClic : activer/désactiver · clic droit : options", "\nClick: toggle · right-click: options"); break;
    case "dark": cls = s.dark ? "on" : ""; tip = `${n} · ${s.dark ? T("activé", "on") : T("désactivé", "off")}` + T("\nClic : basculer", "\nClick: toggle"); break;
    case "vpn": {
      const v = S.vpn;
      svg = mvIcon();
      cls = !v || !v.installed ? "off" : v.state === "connected" ? "on" : v.state === "connecting" ? "busy" : "";
      tip = !v ? n : !v.installed ? T("Mullvad n'est pas installé", "Mullvad isn't installed") : `${n} · ${vpnLabel(v)}` + T("\nClic : connecter/déconnecter · clic droit : pays", "\nClick: connect/disconnect · right-click: country");
      break;
    }
    case "battery": { const b = s.battery; if (!b) return ""; svg = QSVG.battery(b.pct, b.charging); cls = b.charging ? "chg" : b.pct <= 20 ? "low" : ""; tip = `${n} · ${b.pct} %${b.charging ? T(" · en charge", " · charging") : ""}`; break; }
    case "bright": tip = n + T("\nClic ou molette : luminosité des écrans", "\nClick or wheel: screen brightness"); break;
    default: tip = n;
  }
  return `<span class="qc ${cls}" data-q="${q}" data-tip="${esc(tip)}">${svg}</span>`;
}
function vpnLabel(v) {
  const where = [v.city, v.country].filter(Boolean).join(", ");
  return { connected: T("connecté", "connected"), connecting: T("connexion…", "connecting…"), disconnecting: T("déconnexion…", "disconnecting…"), disconnected: T("déconnecté", "disconnected"), error: T("erreur", "error") }[v.state] + (where && v.state !== "disconnected" ? ` · ${where}` : "");
}
function renderQuick() {
  const html = quickList().map(chipFor).join("") || chipFor("sound");
  for (const el of elsOf("quick")) { setHTML(el, html); el.dataset.tip = T("Réglages rapides", "Quick settings"); }
  for (const el of elsOf("mullvad")) {
    const v = S.vpn;
    el.classList.toggle("on", !!(v && v.state === "connected"));
    el.classList.toggle("off", !v || !v.installed || v.state === "disconnected");
    setHTML(el, `${mvIcon()}<b>${!v ? "VPN" : !v.installed ? "—" : v.state === "connected" ? flag(vpnCC(v)) + esc(v.city || v.country || "VPN") : v.state === "connecting" ? "…" : "Off"}</b>`);
    el.dataset.tip = !v ? "Mullvad VPN" : `Mullvad VPN · ${vpnLabel(v)}` + T("\nClic : pays et connexion", "\nClick: country and connection");
  }
}

let qPollT = 0, qBusy = false;
async function quickPoll() {
  if (qBusy || document.hidden) return;
  qBusy = true;
  try {
    const needState = ["wifi", "mic", "bt", "dark", "battery"].some(usesQuick) || (S.pop && ["wifi", "bt", "mic"].includes(S.pop.kind));
    if (needState) S.qs = await invoke("quick_state").catch(() => S.qs);
    if (usesVpn() || (S.pop && S.pop.kind === "vpn")) S.vpn = await invoke("mullvad_status").catch(() => S.vpn);
    renderQuick();
    if (S.pop && S.pop.kind === "vpn") vpnHead();
  } finally { qBusy = false; }
}
function quickSoon(ms = 350) { clearTimeout(qPollT); qPollT = setTimeout(quickPoll, ms); }
setInterval(() => { if (!$("bar").classList.contains("tucked")) quickPoll(); }, 10000);
setTimeout(quickPoll, 600);

function quickClick(q, it) {
  q = q || quickList()[0] || "sound";
  const d = QDEF[q] || {};
  switch (q) {
    case "wifi": case "sound": closePop(); invoke("bar_key", { which: "quick" }); return;
    case "mic": { const m = (S.qs || {}).mic; if (m) { m.muted = !m.muted; renderQuick(); } invoke("quick_mic", { muted: m ? m.muted : true, volume: null }).catch(() => {}).finally(() => quickSoon()); return; }
    case "bt": { const b = (S.qs || {}).bt; if (!b || b.on == null) { launch(d.u); return; } b.on = !b.on; renderQuick(); invoke("quick_radio", { kind: "bluetooth", on: b.on }).catch(() => launch(d.u)).finally(() => quickSoon(800)); return; }
    case "dark": { const s = S.qs || (S.qs = {}); s.dark = !s.dark; renderQuick(); invoke("quick_dark", { on: s.dark }).catch(() => {}).finally(() => quickSoon()); return; }
    case "vpn": vpnToggle(); return;
    case "bright": togglePop("bright", "bright", it); return;
  }
  if (d.key) { closePop(); invoke("bar_key", { which: d.key }); return; }
  if (d.u) launch(d.u);
}
function quickMenu(q, it) {
  q = q || quickList()[0] || "sound";
  const kind = { sound: "mixer", wifi: "wifi", mic: "mic", bt: "bt", bright: "bright", vpn: "vpn" }[q] || "qmore";
  togglePop(kind, kind === "qmore" ? "q:" + q : kind, it, { q });
}
let brT = 0;
function quickWheel(e) {
  const chip = e.target.closest("[data-q]");
  const q = chip ? chip.dataset.q : "sound";
  const up = e.deltaY < 0;
  if (q === "mic") {
    const m = (S.qs || {}).mic;
    if (!m) return;
    m.volume = clamp(Math.round((m.volume + (up ? 0.05 : -0.05)) * 20) / 20, 0, 1);
    m.muted = false;
    renderQuick();
    clearTimeout(volT);
    volT = setTimeout(() => invoke("quick_mic", { muted: false, volume: m.volume }).catch(() => {}), 60);
  } else if (q === "bright") {
    const list = S.bright || [];
    for (const b of list) if (b.ok) { b.value = clamp(b.value + (up ? 5 : -5), 0, 100); invoke("quick_brightness_set", { id: b.id, value: b.value }).catch(() => {}); }
    if (!list.length) loadBright();
  } else volWheel(e);
}

/* --- panneaux --- */
const sw = (on, act, dis) => `<button class="sw${on ? " on" : ""}" data-act="${act}"${dis ? " disabled" : ""}><i></i></button>`;
const qfoot = () => `<div class="sep"></div>` + mi(SVG.edit, T("Personnaliser les réglages rapides…", "Customize quick settings…"), `data-act="qedit"`);
function quickPop(P) {
  const s = S.qs || {};
  let html = "";
  switch (P.kind) {
    case "wifi": {
      const w = s.wifi || {};
      html += `<div class="hd">${QSVG.wifi(3)}<span class="grow">Wi-Fi</span>${w.on == null ? "" : sw(w.on, "qwifi")}</div>`;
      html += `<div id="wl" class="wl">${w.on === false ? `<div class="sub">${T("Le Wi-Fi est désactivé.", "Wi-Fi is off.")}</div>` : `<div class="sub">${T("Recherche des réseaux…", "Looking for networks…")}</div>`}</div>`;
      html += `<div class="sep"></div>` + mi(SVG.gear, T("Paramètres réseau et Internet", "Network & internet settings"), `data-act="qurl" data-u="ms-settings:network"`);
      html += mi(QSVG.chev, T("Plus de réseaux (Windows)", "More networks (Windows)"), `data-act="qurl" data-u="ms-availablenetworks:"`);
      if (w.on !== false) loadWifi();
      break;
    }
    case "mic": {
      const m = s.mic;
      html += `<div class="hd">${QSVG.mic}<span class="grow" title="${esc((m && m.name) || "")}">${esc(micName(m) || T("Micro", "Microphone"))}</span>${m ? sw(!m.muted, "qmic") : ""}</div>`;
      html += m ? `<div class="vol"><span class="vi">${m.muted ? QSVG.micOff : QSVG.mic}</span><span class="nm">${T("Volume du micro", "Mic volume")}</span><input type="range" min="0" max="100" value="${Math.round(m.volume * 100)}" data-mic="1"><span class="pc">${Math.round(m.volume * 100)}</span></div>` : `<div class="sub">${T("Aucun micro.", "No microphone.")}</div>`;
      html += `<div class="sep"></div>` + mi(SVG.gear, T("Paramètres du son", "Sound settings"), `data-act="qurl" data-u="ms-settings:sound"`);
      break;
    }
    case "bt": {
      const b = s.bt || {};
      html += `<div class="hd">${QSVG.bt}<span class="grow">Bluetooth</span>${b.on == null ? "" : sw(b.on, "qbt")}</div>`;
      if (b.on == null) html += `<div class="sub">${T("Pas d'adaptateur Bluetooth détecté.", "No Bluetooth adapter found.")}</div>`;
      html += mi(QSVG.bt, T("Appareils Bluetooth", "Bluetooth devices"), `data-act="qurl" data-u="ms-settings:bluetooth"`);
      html += mi(QSVG.cast, T("Connecter un écran ou une enceinte sans fil", "Connect a wireless display or speaker"), `data-act="qkey" data-k="cast"`);
      break;
    }
    case "bright": {
      html += `<div class="hd">${QSVG.bright}<span>${T("Luminosité", "Brightness")}</span></div><div id="brl"><div class="sub">…</div></div>`;
      html += `<div class="sep"></div>` + mi(QSVG.night, T("Éclairage nocturne", "Night light"), `data-act="qurl" data-u="ms-settings:nightlight"`) + mi(SVG.gear, T("Paramètres d'affichage", "Display settings"), `data-act="qurl" data-u="ms-settings:display"`);
      loadBright();
      break;
    }
    case "vpn": {
      html += `<div class="hd">${mvIcon()}<span class="grow">Mullvad VPN</span><span id="vpnsw"></span></div><div class="sub" id="vpnst"></div><div id="vpnl" class="wl"><div class="sub">…</div></div>`;
      html += `<div class="sep"></div>` + mi(MV_ICON ? `<img src="${MV_ICON}" alt="">` : QSVG.vpn, T("Ouvrir Mullvad", "Open Mullvad"), `data-act="qvpnapp"`);
      setTimeout(() => { vpnHead(); loadRelays(); }, 0);
      if (!S.vpn) quickSoon(0);
      break;
    }
    case "qmore": {
      const d = QDEF[P.q] || {};
      html += `<div class="hd">${typeof QSVG[P.q] === "function" ? QSVG[P.q](3) : QSVG[P.q] || ""}<span>${esc(T(...(d.n || ["", ""])))}</span></div>`;
      if (d.key) html += mi(QSVG.chev, T("Ouvrir", "Open"), `data-act="qkey" data-k="${d.key}"`);
      if (d.u) html += mi(SVG.gear, T("Ouvrir les paramètres", "Open settings"), `data-act="qurl" data-u="${d.u}"`);
      break;
    }
    case "qedit": {
      const cur = quickList();
      html += `<div class="hd"><span>${T("Réglages rapides de la barre", "Taskbar quick settings")}</span></div><div class="sub">${T("Coche ceux à afficher ; les flèches changent l'ordre. Clic droit sur chacun : ses options.", "Tick the ones to show; arrows change the order. Right-click each one for its options.")}</div><div class="qe">`;
      const order = cur.concat(Object.keys(QDEF).filter((q) => !cur.includes(q)));
      for (const q of order) {
        const on = cur.includes(q), i = cur.indexOf(q);
        const svg = typeof QSVG[q] === "function" ? QSVG[q](3, false) : QSVG[q];
        html += `<div class="qr${on ? " on" : ""}"><button class="ck" data-act="qtog" data-q="${q}">${on ? SVG.check : ""}</button>${svg}<span class="tx">${esc(T(...QDEF[q].n))}</span>`;
        if (on) html += `<button class="ar" data-act="qmv" data-q="${q}" data-d="-1"${i === 0 ? " disabled" : ""}>${QSVG.up}</button><button class="ar" data-act="qmv" data-q="${q}" data-d="1"${i === cur.length - 1 ? " disabled" : ""}>${QSVG.down}</button>`;
        html += `</div>`;
      }
      html += `</div>`;
      return html;
    }
  }
  return html + qfoot();
}

async function loadWifi() {
  const draw = (list) => {
    const box = $("wl");
    if (!box || !S.pop || S.pop.kind !== "wifi") return;
    if (!Array.isArray(list)) {
      // Windows 11 24H2+ : lister les réseaux demande l'accès à la position pour les applis de bureau
      box.innerHTML = String(list) === "location"
        ? `<div class="sub">${T("Windows bloque la liste des réseaux : autorise « Permettre aux applications de bureau d'accéder à votre position ».", "Windows blocks the network list: turn on “Let desktop apps access your location”.")}</div>` + mi(SVG.gear, T("Ouvrir les réglages de position", "Open location settings"), `data-act="wloc"`)
        : `<div class="sub">${esc(String(list || T("Wi-Fi indisponible.", "Wi-Fi unavailable.")))}</div>`;
      placePop(); return;
    }
    box.innerHTML = list.length ? list.map((n) => mi(QSVG.wifi(wifiLvl(n.signal)), n.ssid, `data-act="${n.connected ? "wdis" : "wconn"}" data-ssid="${esc(n.ssid)}"`, `<span class="k">${n.connected ? T("Connecté · déconnecter", "Connected · disconnect") : n.secure ? (n.known ? T("Enregistré", "Saved") : QSVG.lock) : T("Ouvert", "Open")}</span>`, n.connected ? "cur" : "")).join("") : `<div class="sub">${T("Aucun réseau trouvé.", "No networks found.")}</div>`;
    placePop();
  };
  const first = await invoke("quick_wifi_list", { scan: false }).catch((e) => e);
  draw(first);
  const fresh = await invoke("quick_wifi_list", { scan: true }).catch((e) => e);
  // nouvelle recherche ratée : on garde la liste déjà affichée
  if (Array.isArray(fresh) || !Array.isArray(first)) draw(fresh);
}
S.bright = null;
async function loadBright() {
  const list = await invoke("quick_brightness").catch(() => []);
  S.bright = Array.isArray(list) ? list : [];
  const box = $("brl");
  if (!box) return;
  box.innerHTML = S.bright.length ? S.bright.map((b) => `<div class="vol"><span class="vi">${QSVG.bright}</span><span class="nm">${esc(b.name)}</span>${b.ok ? `<input type="range" min="0" max="100" value="${b.value}" data-br="${esc(b.id)}"><span class="pc">${b.value}</span>` : `<span class="pc" style="grid-column:span 2">${T("non réglable (DDC/CI)", "not adjustable (DDC/CI)")}</span>`}</div>`).join("") : `<div class="sub">${T("Aucun écran réglable.", "No adjustable display.")}</div>`;
  placePop();
}
function vpnHead() {
  const v = S.vpn, st = $("vpnst"), swEl = $("vpnsw");
  if (!st) return;
  if (!v) { st.textContent = "…"; return; }
  if (!v.installed) { st.textContent = T("Mullvad VPN n'est pas installé (mullvad.net).", "Mullvad VPN isn't installed (mullvad.net)."); swEl.innerHTML = ""; return; }
  st.textContent = vpnLabel(v) + (v.ip && v.state === "connected" ? ` · ${v.ip}` : "");
  swEl.innerHTML = sw(vpnOn(), "qvpn");
  for (const r of document.querySelectorAll("#vpnl [data-cc]")) {
    const loc = v.location || {};
    r.classList.toggle("cur", r.dataset.cc === loc.country && (!r.dataset.city || r.dataset.city === loc.city));
  }
}
let RELAYS = null, vpnOpen = "";
async function loadRelays() {
  if (!RELAYS) RELAYS = await invoke("mullvad_relays").catch(() => []);
  drawRelays();
}
function drawRelays() {
  const box = $("vpnl");
  if (!box) return;
  if (!S.vpn || !S.vpn.installed) { box.innerHTML = ""; placePop(); return; }
  const loc = (S.vpn && S.vpn.location) || {};
  const list = (RELAYS || []).slice().sort((a, b) => (b.code === loc.country) - (a.code === loc.country) || a.name.localeCompare(b.name));
  box.innerHTML = list.length ? list.map((c) => {
    let h = mi(flag(c.code), c.name, `data-act="vcountry" data-cc="${esc(c.code)}"`, c.cities && c.cities.length > 1 ? `<span class="x" data-act="vopen" data-cc="${esc(c.code)}">${vpnOpen === c.code ? QSVG.up : QSVG.down}</span>` : "", c.code === loc.country && !loc.city ? "cur" : "");
    if (vpnOpen === c.code) h += (c.cities || []).map((ct) => mi("", ct.name, `data-act="vcity" data-cc="${esc(c.code)}" data-city="${esc(ct.code)}"`, "", "city" + (c.code === loc.country && ct.code === loc.city ? " cur" : ""))).join("");
    return h;
  }).join("") : `<div class="sub">${T("Liste des pays indisponible.", "Country list unavailable.")}</div>`;
  placePop();
}
function vpnToggle() {
  const v = S.vpn;
  if (!v || !v.installed) { togglePop("vpn", "vpn", elsOf("quick")[0] || elsOf("mullvad")[0]); return; }
  const on = !vpnOn();
  v.state = on ? "connecting" : "disconnecting";
  renderQuick(); vpnHead();
  invoke(on ? "mullvad_connect" : "mullvad_disconnect").catch(() => {}).finally(() => { quickSoon(800); setTimeout(quickPoll, 2500); });
}
function vpnLocate(cc, city) {
  if (S.vpn) { S.vpn.location = { country: cc, city: city || null }; if (S.vpn.installed && S.vpn.state === "connected") S.vpn.state = "connecting"; }
  vpnHead(); renderQuick();
  invoke("mullvad_set_location", { country: cc, city: city || null }).catch(() => {}).finally(() => { quickSoon(800); setTimeout(quickPoll, 3000); });
}

// actions des panneaux de réglages rapides (avant le gestionnaire général des menus)
$("pop").addEventListener("click", (e) => {
  const b = e.target.closest("[data-act]");
  if (!b || !S.pop) return;
  const act = b.dataset.act, s = S.qs || (S.qs = {});
  const stop = () => { e.stopPropagation(); e.preventDefault(); };
  switch (act) {
    case "qurl": stop(); launch(b.dataset.u); break;
    case "qkey": stop(); closePop(); invoke("bar_key", { which: b.dataset.k }); break;
    case "qedit": stop(); openPop("qedit", "qedit", S.pop.anchor); break;
    case "qtog": {
      stop();
      const cur = quickList(), q = b.dataset.q;
      S.p.quick = cur.includes(q) ? cur.filter((x) => x !== q) : cur.concat(q);
      savePrefs(); renderQuick(); renderPop(); quickSoon(0);
      break;
    }
    case "qmv": {
      stop();
      const cur = quickList(), i = cur.indexOf(b.dataset.q), j = i + +b.dataset.d;
      if (i < 0 || j < 0 || j >= cur.length) break;
      [cur[i], cur[j]] = [cur[j], cur[i]];
      S.p.quick = cur;
      savePrefs(); renderQuick(); renderPop();
      break;
    }
    case "qwifi": {
      stop();
      const w = s.wifi || (s.wifi = {});
      w.on = !w.on;
      b.classList.toggle("on", w.on);
      renderQuick();
      invoke("quick_radio", { kind: "wifi", on: w.on }).catch(() => {}).finally(() => { quickSoon(600); setTimeout(() => S.pop && S.pop.kind === "wifi" && renderPop(), 1500); });
      break;
    }
    case "qbt": {
      stop();
      const bt = s.bt || (s.bt = {});
      bt.on = !bt.on;
      b.classList.toggle("on", bt.on);
      renderQuick();
      invoke("quick_radio", { kind: "bluetooth", on: bt.on }).catch(() => {}).finally(() => quickSoon(800));
      break;
    }
    case "qmic": {
      stop();
      const m = s.mic;
      if (!m) break;
      m.muted = !m.muted;
      b.classList.toggle("on", !m.muted);
      renderQuick();
      invoke("quick_mic", { muted: m.muted, volume: null }).catch(() => {}).finally(() => quickSoon());
      break;
    }
    case "wconn": {
      stop();
      const ssid = b.dataset.ssid;
      const k = b.querySelector(".k");
      if (k) k.textContent = T("Connexion…", "Connecting…");
      invoke("quick_wifi_connect", { ssid }).then((r) => {
        if (r === "password") { closePop(); invoke("bar_launch", { path: "ms-availablenetworks:" }).catch(() => {}); return; }
        quickSoon(1500); setTimeout(loadWifi, 2500);
      }).catch((err) => { if (k) k.textContent = String(err || T("Échec", "Failed")); });
      break;
    }
    case "wdis": stop(); invoke("quick_wifi_disconnect").catch(() => {}).finally(() => { quickSoon(800); setTimeout(loadWifi, 1200); }); break;
    case "wloc": stop(); launch("ms-settings:privacy-location"); break;
    case "qvpn": stop(); vpnToggle(); break;
    case "qvpnapp": stop(); launch((S.vpn && S.vpn.app) || "C:\\Program Files\\Mullvad VPN\\Mullvad VPN.exe"); break;
    case "vopen": stop(); vpnOpen = vpnOpen === b.dataset.cc ? "" : b.dataset.cc; drawRelays(); break;
    case "vcountry": stop(); vpnLocate(b.dataset.cc, null); break;
    case "vcity": stop(); vpnLocate(b.dataset.cc, b.dataset.city); break;
  }
}, true);
$("pop").addEventListener("input", (e) => {
  const r = e.target.closest("input[type=range]");
  if (!r) return;
  if (r.dataset.mic) {
    const m = (S.qs || {}).mic;
    if (m) { m.volume = r.value / 100; m.muted = false; }
    r.nextElementSibling.textContent = r.value;
    clearTimeout(volT);
    volT = setTimeout(() => invoke("quick_mic", { muted: false, volume: r.value / 100 }).catch(() => {}), 40);
    renderQuick();
  }
  if (r.dataset.br) {
    const b = (S.bright || []).find((x) => x.id === r.dataset.br);
    if (b) b.value = +r.value;
    r.nextElementSibling.textContent = r.value;
    invoke("quick_brightness_set", { id: r.dataset.br, value: +r.value }).catch(() => {});
  }
}, true);

/* ====================== heure ====================== */

function fmtTime(d, tz, sec) {
  const o = { hour: "2-digit", minute: "2-digit", hour12: !S.p.clock.h24 };
  if (sec) o.second = "2-digit";
  if (tz) o.timeZone = tz;
  try { return d.toLocaleTimeString(LOC, o); } catch { return d.toLocaleTimeString(LOC, { hour: "2-digit", minute: "2-digit" }); }
}
function fmtDate(d) {
  const f = S.p.clock.date;
  if (f === "long") return d.toLocaleDateString(LOC, { weekday: "short", day: "numeric", month: "short" });
  if (f === "num") return d.toLocaleDateString(LOC, { day: "2-digit", month: "2-digit", year: "numeric" });
  return d.toLocaleDateString(LOC, { weekday: "short", day: "numeric", month: "short" }).replace(/\.$/, "");
}
function analog(d, size) {
  const h = (d.getHours() % 12) + d.getMinutes() / 60, m = d.getMinutes() + d.getSeconds() / 60, s = d.getSeconds();
  const hand = (cls, ang, len, w) => { const a = (ang - 90) * Math.PI / 180; return `<line class="${cls}" x1="12" y1="12" x2="${12 + Math.cos(a) * len}" y2="${12 + Math.sin(a) * len}" stroke-width="${w}"/>`; };
  return `<svg class="analog" viewBox="0 0 24 24" width="${size}" height="${size}"><circle class="f" cx="12" cy="12" r="10.6" stroke-width=".8"/>${hand("h", h * 30, 5.2, 2)}${hand("m", m * 6, 7.8, 1.5)}${S.p.clock.seconds ? hand("s", s * 6, 8.6, 0.8) : ""}<circle cx="12" cy="12" r="1.2" fill="var(--accent)"/></svg>`;
}
function renderClock() {
  const d = new Date(), sec = S.p.clock.seconds;
  const ih = ihPx();
  for (const el of elsOf("clock")) {
    const v = S.p.variants.clock;
    let html;
    if (v === "analog") html = analog(d, Math.round(ih - 10));
    else if (v === "inline") html = `<b>${fmtTime(d, null, sec)}</b><span>${esc(fmtDate(d))}</span>`;
    else if (v === "time") html = `<span class="stk"><b>${fmtTime(d, null, sec)}</b></span>`;
    else html = `<span class="stk r"><b>${fmtTime(d, null, sec)}</b><span>${esc(fmtDate(d))}</span></span>`;
    setHTML(el, html);
    el.dataset.tip = d.toLocaleDateString(LOC, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
  }
  for (const el of elsOf("date")) {
    const wd = d.toLocaleDateString(LOC, { weekday: "short" }).replace(/\.$/, "");
    const mo = d.toLocaleDateString(LOC, { month: "short" }).replace(/\.$/, "");
    setHTML(el, S.p.variants.date === "cal" ? `<span class="cal"><i>${esc(mo)}</i><b>${d.getDate()}</b></span>` : `<span class="num">${d.getDate()}</span><span class="stk"><b style="font-size:12px;text-transform:capitalize">${esc(wd)}</b><span>${esc(mo)}</span></span>`);
    el.dataset.tip = d.toLocaleDateString(LOC, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
  }
  for (const el of elsOf("world")) {
    setHTML(el, (S.p.worldClocks || []).slice(0, 3).map((c) => `<span class="stk"><b>${fmtTime(d, c.tz, false)}</b><span>${esc(c.name)}</span></span>`).join(""));
  }
  for (const el of elsOf("progress")) {
    const y0 = new Date(d.getFullYear(), 0, 1), y1 = new Date(d.getFullYear() + 1, 0, 1);
    const m0 = new Date(d.getFullYear(), d.getMonth(), 1), m1 = new Date(d.getFullYear(), d.getMonth() + 1, 1);
    const day = (d.getHours() * 60 + d.getMinutes()) / 14.4;
    setHTML(el, `<span class="bars prog">${bar(T("Jour", "Day"), day)}${bar(T("Mois", "Month"), ((d - m0) / (m1 - m0)) * 100)}${bar(T("Année", "Year"), ((d - y0) / (y1 - y0)) * 100)}</span>`);
  }
}
let clockT = 0;
function clockLoop() {
  clearTimeout(clockT);
  renderClock();
  const step = S.p.clock.seconds && (has("clock") || has("world")) ? 1000 : 60000;
  clockT = setTimeout(clockLoop, step - (Date.now() % step) + 30);
}

/* ====================== météo ====================== */

function wxNow() {
  const w = S.wx;
  if (!w || !w.current) return null;
  const c = w.current;
  return { t: Math.round(c.temperature_2m), feels: Math.round(c.apparent_temperature), code: c.weather_code, day: !!c.is_day, hum: c.relative_humidity_2m, wind: Math.round(c.wind_speed_10m) };
}
const hhmm = (iso) => (iso ? iso.slice(11, 16) : "–");
function renderWeather() {
  const n = wxNow(), w = S.wx, p = S.p.weather;
  const ih = ihPx();
  for (const el of elsOf("weather")) {
    if (p.lat == null) { setHTML(el, `${wxIcon("sunCloud", Math.round(ih * 0.6))}<span class="stk"><b style="font-size:12px">${T("Météo", "Weather")}</b><span>${T("Choisir une ville", "Pick a city")}</span></span>`); el.dataset.tip = T("Clique pour choisir ta ville", "Click to choose your city"); continue; }
    if (!n) { setHTML(el, `${wxIcon("cloud", Math.round(ih * 0.6))}<span class="stk"><b>–</b><span>${esc(p.name)}</span></span>`); continue; }
    const info = wxInfo(n.code, n.day);
    const v = S.p.variants.weather;
    const d = w.daily || {};
    let html = wxIcon(info.icon, Math.round(ih * 0.62));
    if (v === "forecast" && d.time) {
      html += `<span class="big">${n.t}°</span><span class="fc">` + [1, 2, 3].map((i) => `<div>${esc(new Date(d.time[i] + "T12:00").toLocaleDateString(LOC, { weekday: "short" }).replace(/\.$/, ""))}${wxIcon(wxInfo(d.weather_code[i]).icon, 16)}<b>${Math.round(d.temperature_2m_max[i])}°</b></div>`).join("") + `</span>`;
    } else if (v === "detail" && d.time) {
      html += `<span class="stk"><b>${n.t}° <span style="font-weight:500;font-size:11px;color:var(--fg2)">${esc(info.label)}</span></b><span>↑ ${Math.round(d.temperature_2m_max[0])}° · ↓ ${Math.round(d.temperature_2m_min[0])}° · ${esc(p.name)}</span></span>`;
    } else {
      html += `<span class="stk"><b class="big">${n.t}°</b><span>${esc(p.name)}</span></span>`;
    }
    setHTML(el, html);
    el.dataset.tip = `${p.name} · ${info.label}\n${T("Ressenti", "Feels like")} ${n.feels}° · ${T("humidité", "humidity")} ${n.hum} %`;
  }
  for (const el of elsOf("sun")) {
    const d = w && w.daily;
    setHTML(el, `<span class="stk"><b style="display:flex;gap:5px;align-items:center;font-size:12px">${SVG.sunrise.replace("<svg", '<svg width="15" height="15"')}${d ? hhmm(d.sunrise[0]) : "–"}</b><b style="display:flex;gap:5px;align-items:center;font-size:12px">${SVG.sunset.replace("<svg", '<svg width="15" height="15"')}${d ? hhmm(d.sunset[0]) : "–"}</b></span>`);
  }
  if (S.pop && S.pop.kind === "weather") renderPop();
}
function weatherPop() {
  const n = wxNow(), w = S.wx, p = S.p.weather;
  if (!n) return `<div class="sub">${T("Météo indisponible pour l'instant.", "Weather unavailable right now.")}</div>` + mi(SVG.gear, T("Choisir la ville…", "Choose city…"), `data-act="wxset"`);
  const info = wxInfo(n.code, n.day), u = p.unit === "f" ? "mph" : "km/h";
  let html = `<div class="wxhd">${wxIcon(info.icon, 44)}<div><b>${n.t}°</b><span>${esc(p.name)} · ${esc(info.label)}</span></div></div>`;
  const h = w.hourly || {};
  if (h.time) {
    const now = Date.now();
    let i0 = h.time.findIndex((t) => Date.parse(t) >= now - 3600e3);
    if (i0 < 0) i0 = 0;
    html += `<div class="hours">` + [0, 1, 2, 3, 4, 5].map((k) => { const i = i0 + k; return h.time[i] ? `<div>${k ? h.time[i].slice(11, 13) + " h" : T("Maint.", "Now")}${wxIcon(wxInfo(h.weather_code[i], !!h.is_day[i]).icon, 22)}<b>${Math.round(h.temperature_2m[i])}°</b></div>` : ""; }).join("") + `</div>`;
  }
  const d = w.daily || {};
  html += `<div class="kv"><div>${T("Ressenti", "Feels like")}<b>${n.feels}°</b></div><div>${T("Humidité", "Humidity")}<b>${n.hum} %</b></div><div>${T("Vent", "Wind")}<b>${n.wind} ${u}</b></div><div>${T("Pluie", "Rain")}<b>${d.precipitation_probability_max ? d.precipitation_probability_max[0] + " %" : "–"}</b></div><div>${T("Lever", "Sunrise")}<b>${d.sunrise ? hhmm(d.sunrise[0]) : "–"}</b></div><div>${T("Coucher", "Sunset")}<b>${d.sunset ? hhmm(d.sunset[0]) : "–"}</b></div></div>`;
  if (d.time) html += `<div class="hours">` + [1, 2, 3, 4].map((i) => d.time[i] ? `<div>${esc(new Date(d.time[i] + "T12:00").toLocaleDateString(LOC, { weekday: "short" }))}${wxIcon(wxInfo(d.weather_code[i]).icon, 22)}<b>${Math.round(d.temperature_2m_max[i])}° <span style="color:rgba(255,255,255,.45);font-weight:500">${Math.round(d.temperature_2m_min[i])}°</span></b></div>` : "").join("") + `</div>`;
  html += `<div class="sep"></div>` + mi(SVG.gear, T("Changer de ville…", "Change city…"), `data-act="wxset"`);
  return html;
}
let wxT = 0, wxKey = "";
async function weatherLoop() {
  const p = S.p.weather;
  const need = (has("weather") || has("sun")) && p.lat != null;
  const key = `${p.lat},${p.lon},${p.unit}`;
  if (!need) { clearTimeout(wxT); wxKey = ""; return; }
  if (key === wxKey) return; // déjà programmé
  wxKey = key;
  const tick = async () => {
    clearTimeout(wxT);
    if (wxKey !== key) return;
    try { S.wx = await invoke("weather_get", { lat: p.lat, lon: p.lon, unit: p.unit }); } catch {}
    renderWeather();
    wxT = setTimeout(tick, 15 * 60 * 1000);
  };
  tick();
}

/* ====================== mode édition ====================== */

const editing = () => $("bar").classList.contains("editing");
function setEditing(on) {
  $("bar").classList.toggle("editing", on);
  $("edit").classList.toggle("hide", !on);
  $("e-add").innerHTML = SVG.plus + T("Widgets", "Widgets");
  $("e-set").innerHTML = SVG.gear + T("Paramètres", "Settings");
  $("e-done").innerHTML = SVG.check + T("Terminé", "Done");
  closePop();
  peekHide();
  syncBarHeight();
  render();
}
$("e-add").onclick = (e) => { e.stopPropagation(); togglePop("widgets", "widgets", $("e-add")); };
$("e-set").onclick = (e) => { e.stopPropagation(); openSettings("layout"); };
$("e-done").onclick = (e) => { e.stopPropagation(); setEditing(false); };

function addItem(kind) {
  const r = barAdd(finalItems(), kind);
  if (r.items.length === finalItems().length) return;
  S.p.items = r.items;
  render();
  savePrefs();
  const el = ELS.get(r.id);
  if (el) el.animate([{ transform: "scale(.5)", opacity: 0 }, { transform: "none", opacity: 1 }], { duration: 380, easing: "cubic-bezier(.25,1.4,.45,1)" });
}
function removeItem(id) {
  if (!id || id === "apps") return;
  if (id.startsWith("pin:")) { const p = pinPath(id.slice(4)); if (p) pinApp(p, false); return; }
  S.p.items = finalItems().filter((x) => x !== id);
  render();
  savePrefs();
}
function widgetGallery() {
  const list = finalItems();
  let html = `<div class="hd">${SVG.plus}<span class="grow">${T("Widgets", "Widgets")}</span><small>${T("clique pour ajouter", "click to add")}</small></div><div class="wgrid">`;
  for (const [cat, fr, en] of BAR_CATS) {
    html += `<div class="wtitle">${esc(T(fr, en))}</div>`;
    for (const id in BAR_CATALOG) {
      const w = BAR_CATALOG[id];
      if (w.cat !== cat || w.fixed) continue;
      const on = list.includes(id);
      html += `<button class="wcard${on ? " on" : ""}" data-act="${on ? "wrm" : "wadd"}" data-wid="${id}">${barTile(id, 30)}<span><b>${esc(T(...w.name))}</b><span>${esc(T(...w.desc))}</span></span><span class="wk">${on ? SVG.check : SVG.plus}</span></button>`;
    }
  }
  html += `<div class="wtitle">${T("Espaces", "Spacing")}</div>`;
  html += `<button class="wcard" data-act="wadd" data-wid="flex">${barTile("flex", 30)}<span><b>${T("Espace élastique", "Flexible space")}</b><span>${T("Pousse le reste sur le côté", "Pushes things aside")}</span></span><span class="wk">${SVG.plus}</span></button>`;
  html += `<button class="wcard" data-act="wadd" data-wid="gap">${barTile("gap", 30)}<span><b>${T("Espace fixe", "Fixed space")}</b><span>${T("Un petit vide", "A small gap")}</span></span><span class="wk">${SVG.plus}</span></button>`;
  html += `<button class="wcard" data-act="wadd" data-wid="div">${barTile("div", 30)}<span><b>${T("Séparateur", "Divider")}</b><span>${T("Un trait fin", "A thin line")}</span></span><span class="wk">${SVG.plus}</span></button>`;
  return html + `</div>`;
}

/* ====================== glisser-déposer : tout, partout ====================== */

const DRAG = { el: null, kind: "", id: 0, x0: 0, y0: 0, grab: 0, on: false, justDropped: false, out: false, from: null };
$("row").addEventListener("pointerdown", (e) => {
  if (e.button !== 0 || e.target.closest("[data-act=remove]")) return;
  const run = e.target.closest(".apps > .app");
  const it = run ? null : e.target.closest(".it");
  const el = run || it;
  if (!el) return;
  if (!editing() && it && ["flex", "gap", "div"].includes(barKind(it.dataset.id))) return;
  Object.assign(DRAG, { el, kind: run ? "run" : "it", id: e.pointerId, x0: e.clientX, y0: e.clientY, grab: e.clientX - el.getBoundingClientRect().left, on: false, out: false, from: run ? run.parentElement : null });
});
addEventListener("pointermove", (e) => {
  const d = DRAG;
  if (!d.el || e.pointerId !== d.id) return;
  // bouton déjà relâché (pointerup perdu hors de la fenêtre) : on lâche ici
  if (!(e.buttons & 1)) { endDrag(); return; }
  if (!d.on) {
    if (Math.abs(e.clientX - d.x0) < 6 && Math.abs(e.clientY - d.y0) < 6) return;
    d.on = true;
    try { d.el.setPointerCapture(d.id); } catch {}
    d.el.classList.add("dragging");
    $("bar").classList.add("dragging-any");
    closePop();
    peekHide();
    hideTip();
    sendRects();
  }
  const row = $("row");
  const barTop = $("bar").getBoundingClientRect().top;
  d.el.style.transform = "";
  // une appli ouverte sortie de son groupe devient une épingle à cet endroit
  if (d.kind === "run") {
    const g = d.from.getBoundingClientRect();
    const inside = e.clientX >= g.left - 6 && e.clientX <= g.right + 6;
    const parent = inside ? d.from : row;
    if (d.el.parentElement !== parent) { parent.appendChild(d.el); d.el.classList.toggle("it", parent === row); }
  }
  const parent = d.el.parentElement;
  const sibs = [...parent.children].filter((c) => c !== d.el && c.offsetWidth);
  const target = e.clientX - d.grab;
  const center = target + d.el.offsetWidth / 2;
  const before = sibs.find((c) => { const r = c.getBoundingClientRect(); return r.left + r.width / 2 > center; }) || null;
  if (before !== d.el.nextElementSibling) { if (before) parent.insertBefore(d.el, before); else parent.appendChild(d.el); }
  const id = d.el.dataset.id;
  d.out = editing() && d.kind === "it" && id !== "apps" && e.clientY < barTop - 28;
  d.el.classList.toggle("removing", d.out);
  const dy = d.kind === "it" && editing() ? Math.min(0, e.clientY - d.y0) : 0;
  d.el.style.transform = `translate(${target - d.el.getBoundingClientRect().left}px, ${dy}px)`;
  layoutIcons(); // les capsules suivent les icônes qui se décalent
});
function endDrag() {
  const d = DRAG;
  if (!d.el) return;
  const el = d.el, was = d.on;
  d.el = null;
  // sans ça, sendRects() ci-dessous gardait la zone « toute la fenêtre » du glisser : la barre
  // bloquait ensuite les clics au-dessus d'elle comme une fenêtre invisible
  d.on = false;
  if (!was) return;
  el.classList.remove("dragging", "removing");
  $("bar").classList.remove("dragging-any");
  el.style.transform = "";
  d.justDropped = true;
  setTimeout(() => (d.justDropped = false), 0);
  sendRects();
  if (d.kind === "it" && d.out) { removeItem(el.dataset.id); return; }
  if (d.kind === "run") {
    const k = el.dataset.k;
    if (el.parentElement === d.from) {
      [...d.from.children].forEach((c, i) => S.order.set(c.dataset.k, i));
      renderApps();
      return;
    }
    // épingler à l'endroit du dépôt
    const g = groupByKey(k);
    const items = [...$("row").children].map((c) => (c === el ? "pin:" + keyOf(g && g.exe) : c.dataset.id)).filter(Boolean);
    el.remove();
    if (!g || !g.exe) { render(); return; }
    markDirty();
    invoke("bar_pin", { path: g.exe, pin: true, before: null }).then((p) => {
      if (Array.isArray(p)) S.pins = p;
      S.p.items = items;
      render();
      savePrefs();
    }).catch(() => render());
    return;
  }
  S.p.items = [...$("row").children].map((c) => c.dataset.id).filter(Boolean);
  render();
  savePrefs();
}
addEventListener("pointerup", endDrag);
addEventListener("pointercancel", endDrag);
// relâchement perdu (une autre fenêtre est passée devant) : on annule sans rien déplacer
function cancelDrag() {
  const d = DRAG;
  if (!d.el) return;
  const el = d.el, was = d.on;
  d.el = null;
  d.on = false;
  if (!was) return;
  el.classList.remove("dragging", "removing");
  el.style.transform = "";
  $("bar").classList.remove("dragging-any");
  render();
  sendRects();
}
addEventListener("blur", cancelDrag);
document.addEventListener("visibilitychange", () => { if (document.hidden) cancelDrag(); });
listen(EV("bar-drag-cancel"), cancelDrag);
$("row").addEventListener("click", (e) => { if (DRAG.justDropped) { e.stopPropagation(); e.preventDefault(); } }, true);

/* ====================== évènements de l'appli ====================== */

function applyConfig(c) {
  if (!c) return;
  S.pins = c.pins || [];
  const size = ["s", "m", "l", "xl"].includes(c.size) ? c.size : "l";
  document.documentElement.dataset.size = size;
  document.documentElement.style.setProperty("--band", (c.band || 64) + "px");
  // un écho de la config juste après une modif locale ne doit pas l'écraser
  if (Date.now() - dirtyAt < 1500 && prefsSig) { render(); return; }
  applyPrefs(c.prefs, true);
}

listen("bar-windows", (e) => { S.windows = e.payload || []; renderApps(); });
// barres des autres écrans : si un évènement s'est perdu (fenêtre masquée, WebView en pause), on se recale
function resyncWindows() {
  invoke("bar_windows").then((w) => {
    if (Array.isArray(w) && JSON.stringify(w) !== JSON.stringify(S.windows)) { S.windows = w; renderApps(); }
  }).catch(() => {});
}
if (WLABEL !== "bar") {
  setInterval(() => { if (!document.hidden) resyncWindows(); }, 12000);
  document.addEventListener("visibilitychange", () => { if (!document.hidden) resyncWindows(); });
}
listen("bar-config", (e) => applyConfig(e.payload));
listen("bar-prefs", (e) => { if (!DRAG.on) applyPrefs(e.payload); });
listen(EV("bar-wallpaper"), (e) => { S.wall = e.payload || null; layoutGlass(); });
listen(EV("bar-reveal"), (e) => {
  const show = !!e.payload;
  const bar = $("bar");
  if (!show) {
    bar.classList.add("tucked");
    closePop(); peekHide();
  } else {
    // Double rAF après réaffichage HWND (sortie plein écran) : garantit une remontée ressort 100 % fluide sans pop-in brutal
    requestAnimationFrame(() => requestAnimationFrame(() => {
      bar.classList.remove("tucked");
      sysLoop();
    }));
  }
});
listen("bar-edit", (e) => setEditing(e.payload !== false));
// le menu de l'appli (clic droit sur une icône) vient de se fermer : le panneau aussi, comme Windows
// clic dans une autre fenêtre (la barre ne prend jamais le focus : sans ça, rien ne fermait le menu)
listen(EV("bar-outside"), () => {
  if (S.pop && S.pop.kind === "tray" && Date.now() < trayGrace) return;
  if (S.pop || PK.key) { closePop(); peekHide(); }
});
listen("bar-menu-end", () => {
  if (trayMenu && S.pop && S.pop.kind === "tray") { trayMenu = false; closePop(); }
});
listen("bar-dismiss", () => {
  // l'appli d'une icône de notification vient de passer devant pour ouvrir son menu : garder le panneau
  if (S.pop && S.pop.kind === "tray" && Date.now() < trayGrace) return;
  closePop(); peekHide();
});
listen("media", (e) => {
  S.medias = (Array.isArray(e.payload) ? e.payload : e.payload ? [e.payload] : []).filter((m) => m && m.title);
  renderMedia();
  requestAnimationFrame(balance);
});
listen("iphone", (e) => { S.phone = e.payload; renderPhone(); if (S.pop && S.pop.kind === "phone") renderPop(); });
listen("bar-tray", (e) => { S.tray = Array.isArray(e.payload) ? e.payload : []; renderTray(); });
listen("osd", (e) => {
  const o = e.payload;
  if (o && o.kind === "volume" && S.vol) { S.vol.volume = o.value / 100; S.vol.muted = !!o.muted; renderQuick(); }
});
addEventListener("resize", () => {
  layoutGlass();
  sendRects();
  if (Date.now() < _popResizeUntil) return;
  closePop(); peekHide(); whereAmI();
});

// l'écran de cette barre (option « fenêtres de cet écran seulement »)
function whereAmI() {
  invoke("bar_monitor").then((m) => {
    if (m && m !== S.myMon) { S.myMon = m; renderApps(); }
  }).catch(() => {});
}
addEventListener("keydown", (e) => { if (e.key === "Escape") { closePop(); peekHide(); if (editing()) setEditing(false); } });

// pas de menu du navigateur (Actualiser, Inspecter…) sur la barre, sauf dans un champ de texte
document.addEventListener("contextmenu", (e) => { if (!e.target.closest("input, textarea")) e.preventDefault(); });

async function boot() {
  try {
    const st = await invoke("bar_state");
    S.windows = st.windows || [];
    S.wall = st.wall || null;
    S.phone = st.phone || null;
    S.tray = Array.isArray(st.tray) ? st.tray : [];
    if (DEMO && S.wall) document.body.style.background = `url("${S.wall}") 0 0 / 100% 100%`;
    applyConfig(st.config);
    $("bar").classList.toggle("tucked", st.revealed === false);
    whereAmI();
  } catch {
    applyPrefs(null, true);
  }
  refreshVol();
  refreshClaude();
  setInterval(() => { if (!document.hidden) refreshClaude(); }, 5 * 60 * 1000);
  setInterval(() => { if (!document.hidden && has("quick")) refreshVol(); }, 30 * 1000);
  sysLoop();
  sendRects();
}
// Pulsation basse fréquence (~1,25 Hz) des icônes en alerte (.app.flash) sans animation CSS infinite 164 Hz
setInterval(() => {
  if (document.hidden) return;
  const fl = document.querySelectorAll(".app.flash");
  if (!fl.length) return;
  for (const el of fl) el.classList.toggle("fdim");
}, 800);
boot();

/* ====================== démo (ouverture dans un navigateur, sans l'appli) ====================== */

function demoIcon(color, letter) {
  return "data:image/svg+xml," + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".25"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient></defs><rect x="4" y="4" width="56" height="56" rx="15" fill="${color}"/><rect x="4" y="4" width="56" height="56" rx="15" fill="url(#g)"/><text x="32" y="43" font-family="Segoe UI" font-size="28" font-weight="700" fill="#fff" text-anchor="middle">${letter}</text></svg>`);
}
function demoWall() {
  const c = document.createElement("canvas");
  c.width = innerWidth; c.height = innerHeight;
  const x = c.getContext("2d");
  const g = x.createLinearGradient(0, 0, c.width, c.height);
  g.addColorStop(0, "#0b1f4a"); g.addColorStop(0.5, "#3c1f6e"); g.addColorStop(1, "#d8663a");
  x.fillStyle = g; x.fillRect(0, 0, c.width, c.height);
  for (const [col, fx, fy, fr] of [["#35d0ff", 0.12, 0.85, 0.3], ["#ff4fa3", 0.42, 1.0, 0.28], ["#ffd34f", 0.72, 0.8, 0.22], ["#7cff9a", 0.92, 1.05, 0.22]]) {
    const r = c.width * fr, gr = x.createRadialGradient(c.width * fx, c.height * fy, 0, c.width * fx, c.height * fy, r);
    gr.addColorStop(0, col + "cc"); gr.addColorStop(1, col + "00");
    x.fillStyle = gr; x.fillRect(0, 0, c.width, c.height);
  }
  x.strokeStyle = "rgba(255,255,255,.3)"; x.lineWidth = 2;
  for (let i = 0; i < 60; i++) { x.beginPath(); x.moveTo(i * 40, c.height); x.lineTo(i * 40 + 120, c.height - 140); x.stroke(); }
  return c.toDataURL("image/jpeg", 0.9);
}
function demoInvoke(cmd, a) {
  const apps = {
    "c:\\chrome.exe": ["#4285f4", "C", "Google Chrome"], "c:\\code.exe": ["#0078d4", "V", "Visual Studio Code"],
    "c:\\spotify.exe": ["#1db954", "S", "Spotify"], "c:\\discord.exe": ["#5865f2", "D", "Discord"],
    "c:\\explorer.exe": ["#f2b400", "E", "Explorateur de fichiers"], "c:\\claude.exe": ["#d0603a", "✳", "Claude"],
  };
  const q = new URLSearchParams(location.search);
  switch (cmd) {
    case "bar_state": return Promise.resolve({
      windows: [
        { id: 1, title: "WowIsland — GitHub — Google Chrome", exe: "C:\\chrome.exe", active: true, min: false },
        { id: 2, title: "Reddit — Google Chrome", exe: "C:\\chrome.exe", active: false, min: false },
        { id: 3, title: "taskbar.rs — dynamicislan — Visual Studio Code", exe: "C:\\code.exe", active: false, min: false },
        { id: 4, title: "Spotify Premium", exe: "C:\\spotify.exe", active: false, min: true },
        { id: 5, title: "#général — Discord", exe: "C:\\discord.exe", active: false, min: false, flash: true },
        { id: 6, title: "Claude", exe: "C:\\claude.exe", active: false, min: false },
      ],
      config: (() => {
        const size = q.get("size") || "l";
        const prefs = { style: q.get("style") || "liquid", shape: q.get("shape") || "float", weather: { name: "Paris", lat: 48.85, lon: 2.35, unit: "c" } };
        if (q.get("items")) prefs.items = q.get("items").split(",");
        return { pins: ["C:\\pins\\Explorateur de fichiers.lnk", "C:\\pins\\Google Chrome.lnk", "shell:AppsFolder\\SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "C:\\pins\\Steam.lnk"], size, band: { s: 52, m: 58, l: 64, xl: 72 }[size] || 64, pop: 400, prefs };
      })(),
      wall: demoWall(),
      phone: { connected: true, name: "iPhone", battery: 76, charging: true },
      tray: [["#2a2a2a", "☁", "OneDrive"], ["#5865f2", "D", "Discord"], ["#1b2838", "S", "Steam"], ["#0f9d58", "G", "Google Drive"], ["#444", "N", "NVIDIA"], ["#ff6a00", "O", "OBS"]].map(([c, l, n], i) => ({ key: "k" + i, tip: n, icon: demoIcon(c, l), exe: "C:\\" + n + ".exe" })),
      revealed: true,
    });
    case "bar_icon": {
      const pinsDemo = {
        "c:\\pins\\explorateur de fichiers.lnk": { icon: demoIcon("#f2b400", "E"), name: "Explorateur de fichiers", match: { t: "path", v: "c:\\explorer.exe" } },
        "c:\\pins\\google chrome.lnk": { icon: demoIcon("#4285f4", "C"), name: "Google Chrome", match: { t: "path", v: "c:\\chrome.exe" } },
        "shell:appsfolder\\spotifyab.spotifymusic_zpdnekdrzrea0!spotify": { icon: demoIcon("#1db954", "S"), name: "Spotify", match: { t: "path", v: "c:\\spotify.exe" } },
        "c:\\pins\\steam.lnk": { icon: demoIcon("#1b2838", "S"), name: "Steam", match: { t: "path", v: "c:\\steam.exe" } },
      };
      const p = pinsDemo[(a.exe || "").toLowerCase()];
      if (p) return Promise.resolve(p);
      const x = apps[(a.exe || "").toLowerCase()];
      return Promise.resolve(x ? { icon: demoIcon(x[0], x[1]), name: x[2] } : null);
    }
    case "claude_accounts": return Promise.resolve([
      { id: "main", email: "moi@exemple.fr", name: "Perso", plan: "max", usage: [{ key: "five_hour", pct: 42, resets_at: new Date(Date.now() + 2.3 * 3600e3).toISOString() }, { key: "seven_day", pct: 18, resets_at: new Date(Date.now() + 4 * 86400e3).toISOString() }] },
      { id: "compte3", email: "moi@exemple.fr", name: "Perso", plan: "max", same_as: "main", usage: [] },
      { id: "compte2", email: "pro@exemple.fr", name: "Pro", plan: "pro", usage: [{ key: "five_hour", pct: 7, resets_at: new Date(Date.now() + 4.1 * 3600e3).toISOString() }, { key: "seven_day", pct: 64, resets_at: new Date(Date.now() + 3 * 86400e3).toISOString() }] },
    ]);
    case "claude_usage": return Promise.resolve([{ key: "five_hour", pct: 42, resets_at: new Date(Date.now() + 2.3 * 3600e3).toISOString() }, { key: "seven_day", pct: 18, resets_at: new Date(Date.now() + 4 * 86400e3).toISOString() }]);
    case "get_mixer": return Promise.resolve({ devices: [{ id: "d", name: "Haut-parleurs", volume: 0.46, muted: false, default: true }], apps: [{ key: "s", name: "Spotify", volume: 0.8, muted: false, icon: demoIcon("#1db954", "S") }] });
    case "bar_set_pins": return Promise.resolve(a.pins);
    case "bar_temp": return Promise.resolve(46 + Math.sin(Date.now() / 5000) * 4);
    case "bar_thumbs": return Promise.resolve((a.list || []).map((t) => ({ id: t.id, w: 1600, h: 1000 })));
    case "weather_get": {
      const day = (i) => new Date(Date.now() + i * 86400e3).toISOString().slice(0, 10);
      const now = new Date(); now.setMinutes(0, 0, 0);
      const hrs = [...Array(30)].map((_, i) => new Date(now.getTime() + (i - 1) * 3600e3).toISOString().slice(0, 16));
      return Promise.resolve({ current: { temperature_2m: 11.4, apparent_temperature: 9.2, relative_humidity_2m: 71, weather_code: 2, is_day: 1, wind_speed_10m: 14 },
        hourly: { time: hrs, temperature_2m: hrs.map((_, i) => 10 + Math.sin(i / 4) * 3), weather_code: hrs.map((_, i) => [2, 3, 61, 1][i % 4]), is_day: hrs.map(() => 1) },
        daily: { time: [0, 1, 2, 3, 4].map(day), weather_code: [2, 61, 3, 0, 71], temperature_2m_max: [13, 11, 12, 15, 4], temperature_2m_min: [6, 7, 5, 4, -1], sunrise: [0, 1, 2, 3, 4].map((i) => day(i) + "T08:12"), sunset: [0, 1, 2, 3, 4].map((i) => day(i) + "T16:58"), precipitation_probability_max: [10, 80, 30, 0, 60] } });
    }
    case "bar_sys": { const t = Date.now() / 1000; S.dRx = (S.dRx || 0) + 4.8e6 * (1.1 + Math.sin(t / 2)); S.dTx = (S.dTx || 0) + 2.2e5 * (1.2 + Math.cos(t)); return Promise.resolve({ net_rx: S.dRx, net_tx: S.dTx, cpu: Math.max(2, 22 + 16 * Math.sin(t / 3) + Math.random() * 12), ram_used: 11.4 * 1073741824 + Math.sin(t / 9) * 4e8, ram_total: 32 * 1073741824 }); }
    case "bar_pin": return Promise.resolve(a.pin ? [...S.pins.filter((p) => p.toLowerCase() !== a.path.toLowerCase()), a.path] : S.pins.filter((p) => p.toLowerCase() !== a.path.toLowerCase()));
    case "bar_prefs_set": return Promise.resolve(null);
    case "quick_state": return Promise.resolve({ wifi: { on: true, ssid: "Livebox-42", signal: 78 }, bt: { on: true }, mic: { muted: false, volume: 0.7, name: "Micro (Shure MV7)" }, dark: true, battery: { pct: 64, charging: true }, eth: false });
    case "quick_wifi_list": return a.scan ? Promise.reject("location") : Promise.resolve([{ ssid: "Livebox-42", signal: 78, secure: true, connected: true, known: true }, { ssid: "FreeWifi", signal: 40, secure: false, connected: false, known: false }]);
    case "quick_brightness": return Promise.resolve([{ id: "wmi:x", name: "Écran intégré", value: 80, ok: true }, { id: "ddc:y", name: "Odyssey G50A", value: 0, ok: false }]);
    case "mullvad_status": return Promise.resolve({ installed: true, state: "connected", country: "Sweden", city: "Gothenburg", relay: "se-got-wg-001", ip: "1.2.3.4", location: { country: "se", city: "got" } });
    case "mullvad_relays": return Promise.resolve([{ code: "se", name: "Sweden", cities: [{ code: "got", name: "Gothenburg" }, { code: "sto", name: "Stockholm" }] }, { code: "fr", name: "France", cities: [{ code: "par", name: "Paris" }] }]);
    case "bar_monitor": return Promise.resolve(1);
    case "bar_find_exe": return Promise.resolve(/^hol/.test(a.q) ? [{ name: "Hollow Knight", path: "D:\\Jeux\\Hollow Knight\\hollow_knight.exe", dir: "D:\\Jeux\\Hollow Knight" }] : []);
    case "bar_apps": return Promise.resolve([{ name: "Google Chrome", path: "c:\chrome.exe" }, { name: "Visual Studio Code", path: "c:\code.exe" }, { name: "Spotify", path: "c:\spotify.exe" }]);
    default: return Promise.resolve(null);
  }
}
function demoListen(name, f) {
  if (name === "media") setTimeout(() => f({ payload: [{ id: "spotify", title: "Midnight City", artist: "M83", app: "Spotify", playing: true, art: demoIcon("#222", "♪"), current: true }] }), 300);
  return Promise.resolve(() => {});
}
