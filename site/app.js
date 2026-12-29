// Une journée sur l'île. Dix scènes ; un geste passe à la suivante, et tout ce qui bouge entre deux scènes se déduit d'un seul
// nombre, u, qui va de 0 à 1 pendant le passage. Au repos, il ne reste que l'eau.
import { makeStage } from './scene.js';
import { projecteur } from './film.js';
import { gestes } from './gestes.js';
import { ILES, ILES_EN, PANNEAUX } from './donnees.js';
const $ = (q, r = document) => r.querySelector(q), $$ = (q, r = document) => [...r.querySelectorAll(q)];
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), mix = (a, b, t) => a + (b - a) * t;
const ease = (v) => { v = clamp(v); return v * v * (3 - 2 * v); }, ramp = (s, a, b) => ease((s - a) / (b - a));
const bez = (x1, y1, x2, y2) => (x) => { if (x <= 0) return 0; if (x >= 1) return 1; let a = 0, b = 1, t = .5; for (let i = 0; i < 24; i++) { t = (a + b) / 2; if (3 * x1 * t * (1 - t) ** 2 + 3 * x2 * t * t * (1 - t) + t ** 3 < x) a = t; else b = t; } return 3 * y1 * t * (1 - t) ** 2 + 3 * y2 * t * t * (1 - t) + t ** 3; };
const GLISSE = bez(.42, 0, .16, 1), ENVOL = bez(.45, 0, .35, 1);

// ── La journée ──────────────────────────────────────────────────────────────────────────────────────────────────
const NOMS = ['aube', 'notifications', 'codes', 'barre', 'outils', 'musique', 'telechargements', 'vocal', 'partie', 'telecharger'], FIN = 9;
const DUREE = [0, 1.9, 1.6, 1.9, 1.7, 2.2, 1.7, 1.7, 1.6, 1.8];                  // en secondes, pour arriver à la scène k depuis la précédente
const FILM = { 1: [0, 1.9], 2: [0, 1.6], 5: [.9, 1.3], 6: [0, 1.7], 7: [0, 1.7], 8: [0, 1.6], 9: [0, 1.8] };   // début et durée de la vidéo dans le passage
const PHOTO = ['01', '02', '03', '03', '06', '06', '07', '08', '09', '10'];      // ce qu'on voit derrière, au repos
const RELAIS = .56 * 1.9;                                                        // l'instant où la capsule du film devient l'île de la page
const MINUTE = [408, 492, 544, 750, 989, 1125, 1280, 1330, 1430, 1848];
const DEGRE = [[408, 9], [492, 12], [544, 14], [750, 18], [989, 17], [1125, 15], [1280, 11], [1330, 9], [1430, 6], [1848, 9]];
// ce que l'île montre en arrivant : l'instant compté depuis l'arrivée, puis le contenu
const VIE = [[[-9, '']], [[-.5, 'whatsapp']], [[-.45, 'code'], [.9, 'code-copie']], [[-9, 'heure']], [[-9, 'heure']], [[-.55, 'lecture'], [.2, 'musique']], [[-.7, 'lien'], [.6, 'telechargement']], [[-.5, 'maya'], [2.6, 'vocal']], [[-.35, 'lol']], [[-9, '']]];
const CARTE = [2600, 1800], MENU = 1324;                                          // la carte, et le milieu du menu Démarrer dessus
const CIEL = [[408, '#69717f'], [470, '#7f9fc4'], [544, '#86aede'], [690, '#86aede'], [750, '#5cc7c4'], [989, '#1d8fa6'], [1100, '#746f76'], [1125, '#6b6a72'], [1280, '#2a2438'], [1330, '#14203f'], [1430, '#061a3a'], [1700, '#2a2438'], [1848, '#69717f']];   // la couleur du navigateur suit le ciel
const table = (T, s) => { if (s <= T[0][0]) return T[0][1]; for (let i = 1; i < T.length; i++) if (s <= T[i][0]) return mix(T[i - 1][1], T[i][1], (s - T[i - 1][0]) / (T[i][0] - T[i - 1][0])); return T.at(-1)[1]; };

const essai = new URLSearchParams(location.search), racine = document.documentElement;
const RAC = new URL('.', import.meta.url).href, en = racine.lang === 'en', APP = RAC + (en ? 'img/app-en/' : 'img/app/');   // la page anglaise est dans /en/, avec ses propres images
const DIT = en ? { jours: ['Thu', 'Fri'], envoyer: 'Send', lien: 'the link to my PC', label: 'Send the WowIsland link to my PC', copie: 'Link copied', ouvre: 'Open it on your PC', adresse: 'Open this address on your PC', pour: 'For Windows 10 and 11', arrive: 'WowIsland.exe is on its way', hesite: 'If Windows hesitates: More info, then Run anyway' }
  : { jours: ['jeu', 'ven'], envoyer: 'Envoyer', lien: 'le lien à mon PC', label: 'Envoyer le lien de WowIsland à mon PC', copie: 'Lien copié', ouvre: 'Ouvre-le sur ton PC', adresse: 'Ouvre cette adresse sur ton PC', pour: 'Pour Windows 10 et 11', arrive: 'WowIsland.exe arrive', hesite: 'Si Windows hésite : Informations complémentaires, puis Exécuter quand même' };
const ua = navigator.userAgent, telephone = /Android|iPhone|iPad|iPod/.test(ua) || (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1);
const mer = $('#mer'); let stage = null;
if (racine.classList.contains('anime')) { try { stage = makeStage(mer); } catch (e) { console.warn(e); } if (!stage) racine.className = 'calme'; }

// ── Ce que la machine peut donner : 0 tout, 1 allégé, 2 le strict nécessaire ─────────────────────────────────────
let net = false;                                                                // petite machine : au repos, une seule image, mais en pleine définition
let palier = essai.has('palier') ? +essai.get('palier') : stage?.lent ? 2 : telephone || (navigator.hardwareConcurrency || 8) <= 4 || (navigator.deviceMemory || 8) <= 4 ? 1 : 0;
try { palier = Math.max(palier, +sessionStorage.palier || 0); } catch { /* navigation privée */ }
const TOILE = [2.8e6, 1.5e6, stage?.lent ? .2e6 : .7e6]; let coupe = 1;                               // pixels peints au plus, et ce qu'on rabote si ça ne suffit pas
const regle = () => { racine.dataset.palier = palier; if (stage) stage.cote = palier ? 256 : 384; }; regle();

// ── Mesures ─────────────────────────────────────────────────────────────────────────────────────────────────────
let W = 1, H = 1, S = 1, haut = false, film = [1600, 1000], hz = .684, D = 1, barreNav = null;   // H : hauteur sans la barre d'adresse ; S : ce qui reste visible avec
const sx = (u) => W / 2 + (u - .5) * film[0] * Math.max(W / film[0], H / film[1]), sy = (v) => H / 2 + (v - .5) * film[1] * Math.max(W / film[0], H / film[1]);
const nav = $('#nav'), ile = $('#ile'), geante = $('#geante'), archipel = $('#archipel'), monde = archipel.appendChild(document.createElement('div'));
const secs = NOMS.map((id) => { const el = document.getElementById(id); return { id, el, t: $('.titre', el), x: $$('.texte,.monument', el), v: -1, w: -1 }; });
const rebord = document.createElement('div'); rebord.style.cssText = 'position:fixed;top:0;width:0;height:100vh;height:100svh;visibility:hidden'; document.body.append(rebord);
const CAP_M = { hz: .6015, a: [.133, .5145, .864, .626], b: [.052, .511, .944, .626] };
// les titres posés sur la pilule respirent : les deux tiers de la place libre vont entre les deux, le reste au-dessus
function aere() {
  for (const [id, max] of [['aube', .58], ['telecharger', .5]]) {
    const el = $('#' + id), t = $('.titre', el), cap = parseFloat(el.style.getPropertyValue('--cap')), em = parseFloat(getComputedStyle(t).fontSize);
    const dessus = Math.max(...$$('.texte', el).map((e) => e.offsetTop + e.offsetHeight));
    const air = haut ? (id === 'aube' ? .7 : .58) * em : clamp((cap - dessus - em * .93) * .64, em * .2, em * max); t.style.setProperty('--air', air + 'px');
  }
}
const mesureNav = () => { const r = nav.getBoundingClientRect(); barreNav = { x: r.left + r.width / 2, y: r.top + r.height / 2, w: r.width, h: r.height }; reveille(); };
function measure() {
  W = innerWidth; H = stage ? mer.clientHeight : innerHeight; S = Math.min(H, rebord.clientHeight || H); const root = racine.style;
  haut = W / H < .8; film = haut ? [780, 1690] : [1600, 1000]; hz = haut ? CAP_M.hz : .684;
  const c1 = haut ? CAP_M.a : [.191, .429, .809, .757], c2 = haut ? CAP_M.b : [.0875, .387, .913, .762];
  $('#aube').style.setProperty('--cap', sy(c1[1]) + 'px'); const f = $('#telecharger').style;
  f.setProperty('--cap', sy(c2[1]) + 'px'); f.setProperty('--bx', sx(c2[0]) + 'px'); f.setProperty('--by', sy(c2[1]) + 'px'); f.setProperty('--bw', sx(c2[2]) - sx(c2[0]) + 'px'); f.setProperty('--bh', sy(c2[3]) - sy(c2[1]) + 'px');
  root.setProperty('--hz', sy(hz) + 'px');
  aere();
  if (!stage) return;
  D = Math.min(devicePixelRatio || 1, palier ? 1.5 : 2, Math.sqrt(TOILE[palier] / (W * H))) * coupe; net = false; stage.size(W, H, D); mesureNav();
}

// ── Le fond : une photo au repos, une vidéo pendant le passage, et un fondu entre les deux ──────────────────────
const photos = new Map(); let vid = null, bobine = null, fond = { a: null, b: null, t0: 0, ms: 1 }, attendue = -1, cadre = 0;
const chemin = (n) => `${RAC}img/scenes/${n}${haut ? '-m' : ''}.webp`;
function photo(i) {                                                              // décodée à côté, à la taille de l'écran, posée quand rien ne bouge
  const n = PHOTO[i]; if (photos.has(n)) return photos.get(n); const c = cadre, p = { tex: null, img: null, n }; photos.set(n, p);
  p.la = fetch(chemin(n)).then((r) => r.ok ? r.blob() : Promise.reject(r.status)).then((b) => { const l = Math.round(film[0] * Math.max(W / film[0], H / film[1]) * D * 1.05); return l < (haut ? 1170 : 2560) ? createImageBitmap(b, { resizeWidth: l, resizeQuality: 'high' }).catch(() => createImageBitmap(b)) : createImageBitmap(b); })
    .then((b) => { if (c !== cadre) { b.close(); return; } p.img = b; reveille(); }).catch(() => { photos.delete(n); }); return p;
}
const poseTex = (p) => { if (p.img && !p.tex) { p.tex = stage.tex(true); stage.pose(p.tex, p.img, true); p.img.close(); p.img = null; } return p.tex; };
function range(i) {                                                              // on garde la scène, celle d'avant et celle d'après
  const bon = new Set([i - 1, i, i + 1].filter((k) => NOMS[k]).map((k) => PHOTO[k]));
  for (const [n, p] of photos) if (!bon.has(n) && p.tex !== fond.a && p.tex !== fond.b) { if (p.tex) stage.gl.deleteTexture(p.tex); p.img?.close(); photos.delete(n); }
  for (const k of [i, i + 1, i - 1]) if (NOMS[k]) photo(k);
}
function fondre(tex, ms, now) { if (!tex || tex === (fond.b || fond.a)) return; const q = fond.b ? clamp((now - fond.t0) / fond.ms) : 0; fond = { a: fond.b && q > .5 ? fond.b : fond.a || tex, b: fond.a ? tex : null, t0: now, ms }; }
const inverse = (k) => k + 'r';
let econome = !!navigator.connection?.saveData || !!stage?.lent;               // économie de données, ou pas de carte graphique : un fondu à la place des vidéos
let recul = 0;
function prevoit(i, sens) {                                                      // la vidéo du prochain geste, puis celle d'après ; le retour en arrière, seulement si on s'attarde
  clearTimeout(recul); if (econome || !bobine) return; const va = FILM[i + 1] ? ['' + (i + 1)] : [], re = FILM[i] ? [inverse(i)] : [], apres = FILM[i + 2] ? ['' + (i + 2)] : FILM[i + 3] ? ['' + (i + 3)] : [];
  if (sens < 0) return bobine.garde([...re, ...va], FILM[i - 1] ? [inverse(i - 1)] : []);
  bobine.garde(va, apres); recul = setTimeout(() => { if (!trans && scene === i) bobine.garde([...va, ...re], apres); }, 1600);
}

// ── L'île : un ressort pour la forme, un fondu pour le contenu ──────────────────────────────────────────────────
const PASSAGE = { f: [.4135, 0, .5865, .0955], m: [.3986, .0194, .6014, .0661] };   // où se trouve la capsule du film à l'instant du relais
const boites = en ? ILES_EN : ILES; let etat = null, mot = null; const F = { w: 0, h: 0, y: 10, vw: 0, vh: 0, vy: 0, tw: 0, th: 0, ty: 10, on: false };
const src = (n) => n === 'logo' ? RAC + 'img/wowisland.svg' : `${APP}ile-${n}.webp`;
function taille(n) {
  if (n === 'logo') { const [x0, y0, x1, y1] = haut ? PASSAGE.m : PASSAGE.f; return { w: sx(x1) - sx(x0), h: sy(y1) - sy(y0), y: sy(y0), z: 1 }; }
  const b = boites[n === 'heure' ? '0648' : n]; if (!b) return { w: 0, h: 0, y: 10, z: 1 }; const z = Math.min(1.12, (W - 24) / b[2], (H * .72) / b[3], b[3] > 200 ? Math.min(H / 900, W * .3 / b[2]) : 9, H < 500 ? .66 : 9); return { w: b[2] * z, h: b[3] * z, y: 10, z };
}
// Les prochains contenus de l'île, décodés et peints une première fois, presque transparents, pendant que rien ne bouge
const tenues = new Map();
function apprete(i) {
  const noms = new Set([i - 1, i + 1].flatMap((k) => VIE[k] || []).map((x) => haut && x[1] === 'musique' ? 'paroles' : x[1]).concat(i <= 1 ? 'logo' : [], i === 6 ? 'telecharge' : [])), coin = document.createElement('div'); coin.className = 'coin';
  Promise.all([...noms].filter((n) => n && n !== 'heure').map((n) => { let m = tenues.get(n); if (!m) { m = new Image(); m.src = src(n); tenues.set(n, m); } return m.decode().then(() => { const t = taille(n), e = document.createElement('i'), b = boites[n]; e.style.cssText = `width:${t.w}px;height:${t.h}px;` + (n === 'logo' ? `background:url(${src(n)}) center/100% 100%` : `background:url(${src(n)}) ${-b[0] * t.z}px ${-b[1] * t.z}px/${b[4] * t.z}px ${b[5] * t.z}px`); coin.append(e); }, () => {}); }))
    .then(() => { if (trans || scene !== i || !coin.children.length) return; document.body.append(coin); setTimeout(() => coin.remove(), 700); });
}
const sortent = () => $$('i', ile).forEach((e) => { e.classList.add('sort'); setTimeout(() => e.remove(), 260); });
const entre = (i) => { i.classList.add('entre'); ile.append(i); requestAnimationFrame(() => requestAnimationFrame(() => i.classList.remove('entre'))); };
function montre(n, sec) {                                                        // sec : sans ressort, à la place exacte de la capsule du film
  if (haut && n === 'musique') n = 'paroles';
  if (mot) { if (performance.now() < mot.fin && n === mot.n) return; mot = null; etat = 'mot'; racine.classList.remove('parle'); }
  if (n === etat) return; const avant = etat; etat = n; bouge = true; F.on = !!n;
  if (!n) { sortent(); if (sec) { F.y = F.ty = -60; F.w = F.tw = 60; F.h = F.th = 30; F.vw = F.vh = F.vy = 0; $$('i', ile).forEach((e) => e.remove()); } else { F.tw = 60; F.th = 30; F.ty = -60; } return; }
  const t = taille(n); F.tw = t.w; F.th = t.h; F.ty = t.y; if (!avant && !sec) Object.assign(F, { w: 60, h: 30, y: -44, vw: 0, vh: 0, vy: 0 });
  if (sec) Object.assign(F, { w: t.w, h: t.h, y: t.y, vw: 0, vh: 0, vy: 0 });
  sortent(); const i = document.createElement('i'), b = boites[n];
  if (n === 'heure') { i.className = 'horloge'; i.textContent = hh.textContent; i.style.cssText = `width:${t.w}px;height:${t.h}px;margin-left:${-t.w / 2}px;font-size:${t.h * .42}px;line-height:${t.h}px`; }
  else i.style.cssText = n === 'logo' ? `width:100%;height:100%;left:0;background:url(${src(n)}) center/100% 100%` : `width:${t.w}px;height:${t.h}px;margin-left:${-t.w / 2}px;background-image:url(${src(n)});background-size:${b[4] * t.z}px ${b[5] * t.z}px;background-position:${-b[0] * t.z}px ${-b[1] * t.z}px`;
  if (sec) ile.append(i); else entre(i);
}
// ce que l'île dit elle-même, quand on touche au bouton de la fin
function dire(titre, ligne, icone) {
  const l = Math.min(ligne.length > 44 ? 396 : ligne.length * 7.4 + 112, W - 20), haute = ligne.length > 44 ? 88 : 74, i = document.createElement('i'); i.className = 'mot';
  i.innerHTML = `<svg viewBox="0 0 24 24"><path d="${icone}"/></svg><span></span>`; const t = $('span', i); t.textContent = titre; const p = document.createElement('small'); p.textContent = ligne; t.append(p);
  $('#voix').textContent = titre + '. ' + ligne; sortent(); entre(i); racine.classList.add('parle');
  if (!stage) { ile.classList.add('dit'); ile.style.width = l + 'px'; ile.style.height = haute + 'px'; clearTimeout(dire.fin); dire.fin = setTimeout(() => { ile.classList.remove('dit'); racine.classList.remove('parle'); }, 9000); return; }
  if (!F.on) { F.w = 60; F.h = 30; F.y = -44; } Object.assign(F, { on: true, tw: l, th: haute, ty: 10 }); mot = { n: etat || '', fin: performance.now() + 9000 }; bouge = true; reveille();
}
let bouge = true;                                                                // vrai tant que l'île change de forme
function ressort(dt) {
  if (!bouge) return; const n = Math.max(1, Math.ceil(dt / .009)), h0 = dt / n;
  for (let k = 0; k < n; k++) for (const [v, x, t, K, C] of [['vw', 'w', 'tw', 250, 23], ['vh', 'h', 'th', 290, 25], ['vy', 'y', 'ty', 250, 27]]) { F[v] += (K * (F[t] - F[x]) - C * F[v]) * h0; F[x] += F[v] * h0; }
  bouge = Math.abs(F.tw - F.w) + Math.abs(F.th - F.h) + Math.abs(F.ty - F.y) + (Math.abs(F.vw) + Math.abs(F.vh) + Math.abs(F.vy)) * .02 > .3; if (!bouge) { F.w = F.tw; F.h = F.th; F.y = F.ty; F.vw = F.vh = F.vy = 0; }
  const w = Math.max(0, F.w), h = Math.max(0, F.h), s = ile.style; s.width = w + 'px'; s.height = h + 'px'; s.transform = `translate(-50%,${F.y}px)`; s.borderRadius = Math.min(h / 2, 34 + Math.max(0, h - 90) * .02) + 'px'; s.opacity = F.on || F.y > -40 ? 1 : 0;
}

// ── La barre ────────────────────────────────────────────────────────────────────────────────────────────────────
const hj = $('.jour'), hh = $('.h'), [d1] = $$('.date i'), met = $('.meteo'), deg = $('.meteo b');
const chaps = $$('.applis a'), accueil = $('.accueil'); let dernier = '', ici = '';
function poseBarre(m, on) {
  const t = Math.floor(m) % 1440, txt = String(Math.floor(t / 60)).padStart(2, '0') + ':' + String(t % 60).padStart(2, '0');
  if (txt !== dernier) {
    dernier = txt; hh.textContent = txt; for (const e of $$('.horloge', ile)) e.textContent = txt; const j = m < 1440 ? '14' : '15'; if (hj.textContent !== j) { hj.textContent = j; d1.textContent = DIT.jours[+(j !== '14')]; }
    const g = Math.round(table(DEGRE, m)) + '°'; if (deg.textContent !== g) deg.textContent = g; met.classList.toggle('nuit', m > 1235 && m < 1800);
    let ciel = CIEL[0][1]; for (const [t0, c] of CIEL) if (m >= t0) ciel = c; if (ciel !== poseBarre.ciel) { poseBarre.ciel = ciel; $('meta[name=theme-color]').content = ciel; }
  }
  if (on === ici) return; ici = on; accueil.classList.toggle('ici', on === 'aube'); nav.dataset.ici = on; let passe = on !== 'aube';
  for (const a of chaps) { const me = a.hash === '#' + on; a.classList.toggle('ici', me); if (me) { a.setAttribute('aria-current', 'step'); passe = false; } else a.removeAttribute('aria-current'); a.classList.toggle('vu', !me && (passe || on === 'telecharger')); }
}
const G0 = 97, G1 = en ? 5177 : 5165;                                                        // le corps de la barre dans l'image, à 4 px par pixel
function verre(g, glisse) {
  const b = barreNav, base = { ...b, r: 23, rim: 19, bend: 30, blur: 3.2, tint: [.10, .10, .14, .34], fil: 0 };
  if (verre.g !== g) { verre.g = g; nav.style.opacity = 1 - clamp(g * 4); nav.style.pointerEvents = g > .2 ? 'none' : ''; geante.style.visibility = g > .2 ? 'visible' : 'hidden'; geante.style.opacity = clamp((g - .22) * 2.4); }
  if (g <= 0) return base;
  const h = clamp(W * .13, 108, S * .24), K = h / 208, gauche = mix(-1350 * K, W - (G1 + 40) * K, glisse), cx = gauche + (G0 + G1) / 2 * K, y = haut ? S * .565 : H * .64;
  const o = { x: mix(b.x, cx, g), y: mix(b.y, y, g), w: mix(b.w, (G1 - G0) * K, g), h: mix(b.h, h, g) }, k = o.h / 208;
  geante.style.transform = `translate(${o.x - (G0 + G1) / 2 * k}px,${o.y - 167 * k}px) scale(${k})`;
  return { ...o, r: mix(23, h * .385, g), rim: mix(19, h * .30, g), bend: mix(30, h * .62, g), blur: mix(3.2, 1.2, g), tint: [.02, .10, .16, mix(.34, .10, g)], fil: g };
}

// ── Le lagon et l'archipel : un autre monde, qu'on regarde à travers l'île ──────────────────────────────────────
const tire = [0, 0]; let souris = null;
archipel.addEventListener('pointerdown', (e) => { if (e.pointerType === 'touch') return; souris = [e.clientX, e.clientY]; archipel.classList.add('tire'); archipel.setPointerCapture(e.pointerId); });
archipel.addEventListener('pointermove', (e) => { if (souris) { tirer(e.clientX - souris[0], e.clientY - souris[1]); souris = [e.clientX, e.clientY]; } });
for (const n of ['pointerup', 'pointercancel']) archipel.addEventListener(n, () => { souris = null; archipel.classList.remove('tire'); });
function tirer(x, y) { if (scene !== 4 || trans) return; tire[0] = clamp(tire[0] + x, -900, 900); tire[1] = clamp(tire[1] + y, -600, 600); reveille(); }
const base = () => haut ? clamp(Math.min(W / 630, H / 1200), .46, 1.3) : clamp(Math.min(W / 1440, H / 960), .4, 1.6), bord = (v, demi, max) => demi * 2 >= max ? max / 2 : clamp(v, demi, max - demi);   // jamais au-delà de la carte
const camera = (uz, t) => {                                                       // le milieu de l'écran sur la carte, et l'échelle ; le menu Démarrer se pose juste sous l'île
  const b = base(), z = b * mix(2.6, 1, uz), cy = 434 - 84 / b + H / 2 / b;
  return [bord(mix(mix(1400, MENU, uz), haut ? 1900 : 1960, t) - tire[0] / z, W / 2 / z, CARTE[0]), bord(mix(mix(1120, cy, uz), 1230, t) - tire[1] / z, H / 2 / z, CARTE[1]), z];
};
const pose = ([x, y, z], o) => { monde.style.transform = `translate(${W / 2 - x * z}px,${H / 2 - y * z}px) scale(${z})`; monde.style.opacity = o; };
function autreMonde({ p, l, z: uz, t }) {
  // devant le lagon, les fenêtres se peignent d'avance, invisibles et à leur place finale : le passage n'a plus qu'à les déplacer
  const vu = p > 0 && l < 1, attend = !vu && p > 0 && (trans ? trans.k === 4 && !trans.saut : scene === 3 && performance.now() - arrive > 700), vue = vu || attend ? 'block' : 'none';
  if (archipel.style.display !== vue) { archipel.style.display = vue; if (attend) { archipel.style.pointerEvents = 'none'; archipel.style.clipPath = autreMonde.c = ''; pose(camera(1, 0), .004); } }
  if (p <= 0) return null;
  const q = p * p * (.4 + .6 * p), w = mix(F.w, W * 1.75, q), h = mix(F.h, H * 2, q), y0 = mix(F.y, -H * .5, q), portal = { x: W / 2, y: y0 + h / 2, w, h, r: Math.min(w, h) / 2 * (p > .98 ? .5 : 1), plein: p >= 1 }, cam = camera(uz, t);
  if (vu) { pose(cam, ease((.8 - l) / .55) * (p < 1 && palier ? ramp(p, .55, .95) : 1)); archipel.style.pointerEvents = !trans && scene === 4 ? 'auto' : 'none';
    const c = p < 1 && !palier ? `inset(${portal.y - h / 2}px ${W - portal.x - w / 2}px ${H - portal.y - h / 2}px ${portal.x - w / 2}px round ${portal.r}px)` : ''; if (c !== autreMonde.c) { autreMonde.c = c; archipel.style.clipPath = c; } }
  return { portal, lagoon: l, sink: mix(.42, 1, l), cam };
}

// ── Les titres s'étirent comme l'île ────────────────────────────────────────────────────────────────────────────
let naissance = 0;
// le haut de la capsule dans le film, pour que le titre soit poussé par elle
const pousse = (u) => { const q = ENVOL(u / .56), y = mix(19.5, 68.5, q), z = mix(1.1, haut ? 69.3 : 27.2, q), a = Math.tan(Math.atan(z / y) + Math.asin(2 / Math.hypot(y, z))) * (haut ? 43 : 36) / 36; return -a * (haut ? 780 / 1690 : 1.6) * film[1] * Math.max(W / film[0], H / film[1]); };
function titre(i, v, leve, cam) {
  const c = secs[i]; if (i === 4 && v > .002 && cam) { const [X, Y, z] = cam, k = haut ? .9 : 1; c.t.style.transform = `translate(${W / 2 + ((haut ? 1046 : 640) - X) * z}px,${H / 2 + ((haut ? 1036 : 806) - Y) * z}px) scale(${z * k})`; }
  if (c.v === v && c.leve === leve) return; c.v = v; c.leve = leve; const vu = v > .002; if (c.vu !== vu) { c.vu = vu; c.el.classList.toggle('vue', vu); } if (!vu) return;
  if (i !== 4) {
    if (palier) c.t.style.transform = `translateY(${leve}px) scaleX(${mix(.72, 1, v)})`;
    else { const w = Math.round(mix(40, 130, v) * 2) / 2; if (w !== c.w) { c.w = w; c.t.style.setProperty('--w', w); } c.t.style.transform = leve ? `translateY(${leve}px)` : ''; }
  }
  c.t.style.opacity = clamp(v * 1.7 - .1); const o = clamp(v * 2.2 - 1.2); for (const x of c.x) x.style.opacity = o;
}

// ── Où en est la page : la scène où l'on est, ou le passage en cours ────────────────────────────────────────────
let scene = 0, trans = null, suivante = 0, insiste = 0, arrive = 0, avance = 1;
const REPOS = (i) => ({ p: i === 3 || i === 4 ? 1 : 0, l: i === 4 ? 0 : 1, z: i === 4 ? 1 : 0, t: 0, g: i === 3 ? 1 : 0 });
function vers(i, now = performance.now()) {
  i = clamp(i, 0, FIN); if (trans) { suivante = i; trans.vite = 2.3; return; } if (i === scene) return;
  const dir = Math.sign(i - scene), saut = Math.abs(i - scene) > 1, k = Math.max(i, scene);
  trans = { a: scene, b: i, dir, k, saut, T: 0, D: saut ? 1 : DUREE[k], r: 1, vite: 1, film: !saut && FILM[k], cle: dir > 0 ? '' + k : inverse(k), L: null, sans: false, dits: 0, de: MINUTE[scene] };
  avance = dir; insiste = 0; autrefois = performance.now(); photo(i); if (scene !== 4) tire[0] = tire[1] = 0; racine.classList.add('parti');
  if (trans.film) { trans.debut = dir > 0 ? FILM[k][0] : DUREE[k] - FILM[k][0] - FILM[k][1]; if (!bobine?.a(trans.cle)) trans.sans = true; }
  montre(i === 0 && !saut ? 'logo' : i === 0 || i === FIN || (k === 1 && !saut && !trans.sans) ? '' : dir > 0 && scene === 6 ? 'telecharge' : 'heure');
  const n = i + dir; const apres = dir > 0 ? n : i; if (NOMS[n] && FILM[apres] && !saut && !econome) bobine?.charge(dir > 0 ? '' + n : inverse(i)); reveille();
}
// un geste. Pendant un passage : le premier insiste le presse un peu, le deuxième demande déjà la suite.
function demande(d) {
  if (Math.abs(d) > 1) return vers(d > 0 ? FIN : 0);
  if (!trans) return vers(scene + d);
  const u = trans.T / trans.D; insiste++;
  if (d !== trans.dir && !trans.saut) { suivante = trans.a; trans.vite = 2.6; } else if (u > .66 || insiste > 1) { suivante = clamp(trans.b + d, 0, FIN); trans.vite = 2.2; } else trans.vite = 1.4;
}
function finit(now) {
  const { b, L, a } = trans; scene = b; trans = null; arrive = now; if (L) { L.fin(); }
  attendue = b; range(b); if (b === 3 || b === 5) for (const i of monde.children) i.decode().catch(() => {});   // les fenêtres de la carte seront prêtes au prochain geste
  history.replaceState(0, '', b ? '#' + NOMS[b] : location.pathname + location.search);
  if (a !== b) $('#voix').textContent = ''; const n = suivante; suivante = -1; cadence();
  if (n >= 0 && n !== b) { vers(n, now); trans.vite = trans.r = 1.6; } else { prevoit(b, avance); setTimeout(() => { if (!trans && scene === b) apprete(b); }, 350); }
}
suivante = -1;

// La machine suit-elle ? On compte pendant les passages ; si ça accroche, on allège tout de suite et on s'en souvient.
let lentes = 0, vues = 0, autrefois = 0, somme = 0;
function cadence() {
  const peine = vues > 9 && somme / vues > 48;                                   // moins de vingt images par seconde : on arrête les vidéos, un fondu coûte bien moins
  if (peine || (vues > 24 && lentes / vues > .22)) { if (peine) { palier = 2; econome = true; coupe = Math.max(.7, coupe - .15); regle(); measure(); } else if (palier < 2) { palier++; regle(); measure(); } else if (coupe > .7 && !stage.lent) { coupe -= .15; measure(); } else econome = true;
    try { sessionStorage.palier = palier; } catch { /* privé */ } }
  vues = lentes = somme = 0;
}

// ── La boucle ───────────────────────────────────────────────────────────────────────────────────────────────────
const lum = [-.45, -.89], vise = [-.45, -.89]; let avant = 0, debut = 0, dessin = 0, reveil = 0, marche = false, boucle = 0, amp = 1, geste = 0;
const reveille = () => { reveil = performance.now(); if (!marche && naissance) { marche = true; boucle = requestAnimationFrame(tick); } };
addEventListener('pointermove', (e) => { if (e.pointerType !== 'mouse') return; const x = e.clientX / W - .5, y = e.clientY / H - 1.15, l = Math.hypot(x, y) || 1; vise[0] = x / l; vise[1] = y / l; if (palier < 2) reveille(); }, { passive: true });

function passage(now, dt) {
  const t = trans; t.r += (t.vite - t.r) * Math.min(1, dt * 9); let c = 1;
  if (t.film && !t.sans) {                                                       // la vidéo donne l'heure : la page se cale dessus sans à-coup
    if (!t.L && t.T >= t.debut) { t.L = bobine.lance(t.cle, t.r); if (!t.L) t.sans = true; else t.t0 = now; }
    if (t.L) { t.L.vitesse(Math.round(t.r * 20) / 20); t.L.sonde?.();
      const ou = t.L.v.currentTime; if (ou !== t.ou) { t.ou = ou; t.bouge = now; }   // une vidéo qui cale ne doit jamais retenir la page
      if (t.L.mort || (!t.L.parti && now - t.t0 > 450) || (t.L.parti && !t.L.v.ended && now - t.bouge > 350)) { t.L.fin(); t.L = null; t.sans = true; }
      else if (!t.L.v.ended) { const e = t.debut + t.L.v.currentTime - t.T; if (Math.abs(e) > .45 && t.L.parti) t.T += e; else c = clamp(1 + e * 7, t.L.parti ? .5 : .15, 1.7); } } }
  t.T += dt * t.r * c;
  if (t.L?.neuf) { t.L.neuf = false; vid ||= stage.tex(false); stage.pose(vid, t.L.v); t.vu = t.L.t; if (fond.b !== vid && fond.a !== vid) fondre(vid, 110, now); else if (fond.a === vid && fond.b) fond = { a: vid, b: null }; }
  const T = Math.min(t.T, t.D), u = t.dir > 0 || t.saut ? T / t.D : 1 - T / t.D, k = t.k, E = {}, P = new Array(10).fill(0);
  // sans vidéo prête, ou vers une scène éloignée : la photo d'arrivée se fond dans celle de départ
  if ((t.sans || t.saut || !t.film) && !t.fondu && (t.saut || t.film)) { const p = photo(t.b); if (p.img || p.tex) { t.fondu = true; fondre(poseTex(p), t.saut ? 620 : 800, now); } }
  if (t.saut) {
    const A = REPOS(t.a), B = REPOS(t.b), m = ramp(u, .08, .86), autre = B.p ? B : A; Object.assign(E, { p: mix(A.p, B.p, m), l: autre.l, z: autre.z, t: 0, g: mix(A.g, B.g, ramp(u, .1, .8)) }); P[t.a] = 1 - ramp(u, 0, .34); P[t.b] = ramp(u, .52, 1);
  } else {
    Object.assign(E, { p: 0, l: 1, z: 0, t: 0, g: 0 }); P[k - 1] = 1 - ramp(u, 0, .27); P[k] = ramp(u, .62, .97);
    if (k === 1) P[0] = 1 - ramp(u, .05, .30);
    if (k === 3) { E.p = ramp(u, .06, .60); E.g = ramp(u, .40, .96); }
    if (k === 4) { E.p = 1; E.g = 1 - ramp(u, 0, .48); E.l = 1 - ramp(u, .08, .46); E.z = GLISSE((u - .06) / .94); P[4] = ramp(u, .5, .8); }
    if (k === 5) { E.p = 1 - ramp(u, .42, .82); E.l = 0; E.z = 1; E.t = ramp(u, 0, .62); P[4] = 1 - ramp(u, 0, .3); P[5] = ramp(u, .70, .98); }
  }
  // l'île pendant le passage
  if (k === 1 && !t.saut && !t.sans) {
    const v = t.vu ?? -1; if (t.dir > 0 && !t.relais && v >= RELAIS - .004) { t.relais = true; montre('logo', true); }
    if (t.dir < 0 && !t.relais && v >= DUREE[1] - RELAIS - .02) { t.relais = true; montre('', true); }
  }
  const reste = t.D - T; for (const [q, n] of VIE[t.b]) if (-reste >= q && q < 0 && q > -9 && !(k === 1 && t.dir > 0 && !t.sans && !t.saut && !t.relais)) montre(n);
  E.minute = mix(MINUTE[t.a], MINUTE[t.b], ease(T / t.D)); E.on = T / t.D > .5 ? t.b : t.a; E.P = P; E.u = u; E.k = k; E.leve = k === 1 && !t.saut ? pousse(u) - pousse(0) : 0;
  if (T >= t.D && (!t.L || t.L.v.ended || t.L.mort || now - (t.tard ||= now) > 160)) finit(now);
  return E;
}
function tick(now) {
  boucle = requestAnimationFrame(tick);
  const vif = trans || bouge || fond.b || now - reveil < 900 || now - naissance < 1800 || (scene === 3 && palier < 2);
  if (!vif && palier > 1 && amp <= 0 && attendue < 0) {                          // petite machine : au repos, une dernière image bien nette, puis plus rien
    if (net) { cancelAnimationFrame(boucle); marche = false; return; } net = true; stage.size(W, H, Math.max(D, Math.min(devicePixelRatio || 1, 1.5, Math.sqrt(2.2e6 / (W * H)))));
  } else if (vif && net) { net = false; stage.size(W, H, D); }
  if (!vif && now - dessin < 31) return;                                         // rien ne bouge que l'eau : trente images par seconde lui suffisent
  const dt = Math.max(0, Math.min(.1, (now - avant) / 1000 || .016)); avant = now; dessin = now; if (!debut) debut = now;
  if (trans && trans.T > 0) { vues++; somme += now - autrefois; if (now - autrefois > 25) lentes++; } autrefois = now;
  lum[0] += (vise[0] - lum[0]) * .06; lum[1] += (vise[1] - lum[1]) * .06;
  if (mot && now > mot.fin) montre(mot.n || '');
  let E; if (trans) E = passage(now, dt);
  else {
    E = { ...REPOS(scene), minute: MINUTE[scene], on: scene, leve: 0, P: new Array(10).fill(0) }; E.P[scene] = scene || now - naissance > 1400 ? 1 : 1 - Math.pow(1 - clamp((now - naissance) / 1300), 4);
    if (!mot) { let n; for (const [q, c] of VIE[scene]) if (now - arrive >= q * 1000) n = c; if (n !== undefined) montre(n); }
    if (attendue === scene) { const p = photo(scene); if (p.img || p.tex) { attendue = -1; fondre(poseTex(p), fond.a ? 420 : 1, now); } }
    else if (!vif) { let fait = false; for (const p of photos.values()) if (p.img) { poseTex(p); fait = true; break; }
      if (!fait && !vid) { const v = bobine?.apercu(); if (v) { vid = stage.tex(false); stage.pose(vid, v); } } }   // les voisines se posent une par une, quand rien ne bouge
  }
  ressort(dt); poseBarre(E.minute, NOMS[E.on]);
  const m = autreMonde(E); for (let i = 0; i < 10; i++) titre(i, E.P[i], i ? 0 : E.leve, m?.cam);
  amp += ((trans || (palier > 1 && now - reveil > 1500) ? 0 : 1) - amp) * Math.min(1, dt * (trans ? 14 : 2.2)); if (amp < .01) amp = 0;
  const q = fond.b ? clamp((now - fond.t0) / fond.ms) : 0; if (q >= 1) fond = { a: fond.b, b: null };
  const glisse = scene === 3 && !trans ? .437 + .16 * Math.sin((now - arrive) / 7000) : trans ? (trans.a === 3 ? (trans.gl ??= verre.gl) : .437 - .22 * (1 - ease(trans.T / trans.D))) : .437; verre.gl = glisse;
  if (fond.a) stage.draw({ a: fond.a, b: fond.b, mix: ease(q), amp, time: (now - debut) / 1000, film, horizon: hz, mapSize: CARTE, light: lum, glass: essai.has('nu') ? null : verre(E.g, glisse), portal: null, lagoon: 1, sink: 1, cam: [1, 1, 1], ...m });
  if (fond.a && !tick.peint) { tick.peint = true; racine.classList.add('peint'); }
}
const va = (id) => { const i = NOMS.indexOf(id); if (i < 0) return false; vers(i); return true; };

const DESCENDRE = 'M12 4v10m0 0-4-4m4 4 4-4M5 16v2.5A1.5 1.5 0 0 0 6.5 20h11a1.5 1.5 0 0 0 1.5-1.5V16', COPIER = 'M9 9h10v11H9zM5 15V4h10', bouton = $('.monument');
// ── Le bouton : un .exe ne sert à rien sur un téléphone, alors il s'envoie le lien ──────────────────────────────
if (telephone) {
  $('b', bouton).textContent = DIT.envoyer; $('small', bouton).textContent = DIT.lien; bouton.setAttribute('aria-label', DIT.label);
  bouton.addEventListener('click', async (e) => { e.preventDefault(); const url = 'https://wowisland.netlify.app/' + (en ? 'en/' : ''); try { if (navigator.share) await navigator.share({ title: 'WowIsland', url }); else { await navigator.clipboard.writeText(url); dire(DIT.copie, DIT.ouvre, COPIER); } } catch (x) { if (x.name !== 'AbortError') dire('wowisland.netlify.app', DIT.adresse, COPIER); } });
} else {
  if (!/Windows/.test(ua)) $('small', bouton).textContent = DIT.pour;
  bouton.addEventListener('click', () => dire(DIT.arrive, DIT.hesite, DESCENDRE));
}
// ── La langue : le choix est retenu, et l'autre page s'ouvre sur la même scène ───────────────────────────────────
$('.langue').addEventListener('click', (e) => { const a = e.currentTarget; try { localStorage.langue = a.hreflang; } catch { /* navigation privée */ } a.hash = ici && ici !== 'aube' ? ici : ''; });
matchMedia('(prefers-reduced-motion: reduce)').addEventListener?.('change', () => location.reload());

if (stage) {
  addEventListener('click', (e) => { const a = e.target.closest?.('a[href^="#"]'); if (a && va(a.hash.slice(1))) e.preventDefault(); });
  addEventListener('hashchange', () => va(location.hash.slice(1) || 'aube'));
  addEventListener('focusin', (e) => { const x = e.target.closest?.('section'); if (x && !x.classList.contains('vue')) va(x.id); });   // au clavier, la scène suit le lien
  addEventListener('scroll', () => scrollTo(0, 0));                              // la page ne défile pas : une recherche dans la page pourrait la pousser
  history.scrollRestoration = 'manual'; gestes({ demande, tire: tirer, zoome: () => (visualViewport?.scale || 1) > 1.02 });
  monde.style.width = CARTE[0] + 'px'; monde.style.height = CARTE[1] + 'px';
  scene = Math.max(0, NOMS.indexOf(location.hash.slice(1))); arrive = performance.now(); measure();
  if (scene) fetch(chemin('01')).catch(() => {});
  const ouvre = () => { cadre++; for (const p of photos.values()) { if (p.tex) stage.gl.deleteTexture(p.tex); p.img?.close(); } photos.clear(); fond = { a: null, b: null }; vid && stage.gl.deleteTexture(vid); vid = null; attendue = scene; bobine?.fermer(); bobine = projecteur(haut); };
  ouvre(); let retaille = 0;
  addEventListener('resize', () => { if (innerWidth === W && mer.clientHeight === H) return; const h = haut; measure(); if (trans) { trans.L?.fin(); trans.L = null; trans.sans = true; } etat = null; $$('i', ile).forEach((e) => e.remove()); for (const c of secs) c.v = -1; verre.g = -1; if (haut !== h) { ouvre(); photo(scene); } clearTimeout(retaille); retaille = setTimeout(() => { range(scene); prevoit(scene, avance); }, 300); reveille(); });
  new ResizeObserver(mesureNav).observe(nav);
  mer.addEventListener('webglcontextlost', (e) => e.preventDefault()); mer.addEventListener('webglcontextrestored', () => location.reload());
  document.addEventListener('visibilitychange', () => { avant = autrefois = performance.now(); if (!document.hidden) reveille(); });
  // la mer d'abord ; la carte et ses panneaux ensuite, sans gêner la première image
  const suite = async () => { prevoit(scene, 1); range(scene); for (let i = 0; i < 26 && scene < 2 && !trans && FILM[scene + 1] && !econome && !bobine?.a('' + (scene + 1)); i++) await new Promise((r) => setTimeout(r, 100));   // le premier passage d'abord
    const map = new Image(); map.src = haut || palier ? RAC + 'img/archipel-m.webp' : RAC + 'img/archipel.webp';
    map.decode().then(() => createImageBitmap(map)).then((b) => { const pose = () => { if (trans) return setTimeout(pose, 400); stage.map(b); stage.echauffe(); b.close(); }; pose(); }).catch(() => {});
    for (const p of PANNEAUX) { const i = new Image(); i.decoding = 'sync'; i.src = `${APP}p-${p.n}.webp`; i.alt = ''; i.style.cssText = `left:${p.img[0]}px;top:${p.img[1]}px;width:${p.img[2]}px;height:${p.img[3]}px`; monde.append(i); }
    apprete(scene); };
  const attendre = (p, ms) => Promise.race([p, new Promise((r) => setTimeout(r, ms))]);
  await attendre(Promise.all([photo(scene).la, document.fonts?.load('600 100px "Google Sans Flex"').catch(() => {})]), 1600);
  naissance = performance.now(); arrive = scene ? naissance + 300 : naissance; racine.classList.add('pret'); reveille(); setTimeout(suite, 60);
  if (essai.has('essai')) window.__ile = { va, dire, demande, vers, petit: (h) => { rebord.style.height = h + 'px'; measure(); }, get scene() { return scene; }, get trans() { return trans && { ...trans, L: !!trans.L }; }, get etat() { return { ...bobine.etat, palier, D, coupe, photos: [...photos.keys()], marche, sans: trans?.sans }; },
    saute(i) { if (trans) { trans.L?.fin(); trans = null; } scene = i; arrive = performance.now() - 5000; attendue = i; fond = { a: fond.b || fond.a, b: null }; range(i); prevoit(i, 1); reveille(); }, get calme() { return !trans && !bouge && !fond.b && attendue < 0 && now0() - reveil > 200; } };
} else {
  // la page telle quelle : la barre suit la lecture
  const suit = () => { const k = clamp(Math.round(scrollY / innerHeight), 0, FIN); poseBarre(MINUTE[k], NOMS[k]); };
  measure(); suit(); addEventListener('scroll', suit, { passive: true }); addEventListener('resize', measure);
}
document.fonts?.ready.then(() => { aere(); if (stage) mesureNav(); });
function now0() { return performance.now(); }
