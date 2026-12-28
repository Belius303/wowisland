// Une journée sur l'île. Le défilement est l'heure : tout ce qui bouge ici se déduit de s, compté en écrans.
import { makeStage } from './scene.js';
import { ouvrirFilm } from './film.js';
import { ILES, PANNEAUX } from './donnees.js';
const $ = (q, r = document) => r.querySelector(q), $$ = (q, r = document) => [...r.querySelectorAll(q)];
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), mix = (a, b, t) => a + (b - a) * t;
const ease = (v) => { v = clamp(v); return v * v * (3 - 2 * v); }, ramp = (s, a, b) => ease((s - a) / (b - a));
const along = (T, s, soft) => { if (s <= T[0][0]) return T[0][1]; for (let i = 1; i < T.length; i++) if (s <= T[i][0]) { const t = (s - T[i - 1][0]) / (T[i][0] - T[i - 1][0]); return mix(T[i - 1][1], T[i][1], soft ? ease(t) : t); } return T.at(-1)[1]; };

// ── La journée ──────────────────────────────────────────────────────────────────────────────────────────────────
const FIN = 14;
const IMAGE = [[0, 0], [.12, 0], [1.2, 50], [1.6, 54], [2.65, 90], [3.1, 92], [3.8, 95], [6.9, 117], [7.55, 123], [8.3, 131], [9.3, 176], [9.75, 179], [10.75, 218], [11.15, 221], [12.2, 256], [12.65, 259], [13.75, 296]];
const MINUTE = [[0, 408], [.3, 408], [1.2, 492], [1.6, 492], [2.6, 544], [3.05, 544], [4.25, 750], [4.85, 750], [5.65, 989], [6.6, 989], [7.7, 1125], [8.25, 1125], [9.3, 1280], [9.8, 1280], [10.75, 1330], [11.15, 1330], [12.2, 1430], [12.65, 1430], [13.75, 1848]];
const DEGRE = [[408, 9], [492, 12], [544, 14], [750, 18], [989, 17], [1125, 15], [1280, 11], [1330, 9], [1430, 6], [1848, 9]];
const SCENE = {   // entrée, posée, départ, partie ; et l'endroit où un lien t'amène
  aube: [-2, -1, .1, .42, 0], notifications: [.85, 1.2, 1.55, 1.8, 1.35], codes: [2.2, 2.6, 3, 3.25, 2.8], barre: [3.9, 4.25, 4.8, 5.05, 4.45], outils: [5.3, 5.65, 6.6, 6.9, 5.9],
  musique: [7.4, 7.75, 8.2, 8.5, 7.95], telechargements: [8.95, 9.3, 9.75, 10, 9.5], vocal: [10.4, 10.8, 11.1, 11.4, 10.95], partie: [11.85, 12.2, 12.6, 12.9, 12.4], telecharger: [13.35, 13.75, 90, 99, 14],
};
const ILE = [[-9, ''], [.86, 'logo'], [.98, 'whatsapp'], [1.8, 'heure'], [2.35, 'code'], [2.72, 'code-copie'], [3.2, 'heure'], [3.7, 'heure'], [5.3, 'heure'], [6.95, 'heure'], [7.35, 'lecture'], [7.62, 'musique'], [8.4, 'lecture'], [8.75, 'lien'], [9.1, 'telechargement'], [9.72, 'telecharge'], [10.1, 'heure'], [10.5, 'maya'], [11.05, 'vocal'], [11.5, 'heure'], [12, 'lol'], [12.75, 'heure'], [13.05, '']];
const CARTE = [2600, 1800];
const CIEL = [[408, '#69717f'], [470, '#7f9fc4'], [544, '#86aede'], [690, '#86aede'], [750, '#5cc7c4'], [989, '#1d8fa6'], [1100, '#746f76'], [1125, '#6b6a72'], [1280, '#2a2438'], [1330, '#14203f'], [1430, '#061a3a'], [1700, '#2a2438'], [1848, '#69717f']];   // la couleur du navigateur suit le ciel

const essai = new URLSearchParams(location.search), racine = document.documentElement;
const mer = $('#mer'); let stage = null;
if (racine.classList.contains('anime')) { try { stage = makeStage(mer); } catch (e) { console.warn(e); } if (!stage) racine.className = 'calme'; }

// ── Mesures ─────────────────────────────────────────────────────────────────────────────────────────────────────
let W = 1, H = 1, S = 1, haut = false, film = [1600, 1000], hz = .684, D = 1, finesse = 1.5;   // H : hauteur sans la barre d'adresse ; S : ce qui reste visible avec
const sx = (u) => W / 2 + (u - .5) * film[0] * Math.max(W / film[0], H / film[1]), sy = (v) => H / 2 + (v - .5) * film[1] * Math.max(W / film[0], H / film[1]);
const nav = $('#nav'), ile = $('#ile'), geante = $('#geante'), archipel = $('#archipel'), monde = archipel.appendChild(document.createElement('div'));
const secs = Object.keys(SCENE).map((id) => ({ id, el: document.getElementById(id), t: document.getElementById(id).querySelector('.titre'), k: SCENE[id], w: -1 }));
const rebord = document.createElement('div'); rebord.style.cssText = 'position:fixed;top:0;width:0;height:100vh;height:100svh;visibility:hidden'; document.body.append(rebord);
// les titres posés sur la pilule respirent : les deux tiers de la place libre vont entre les deux, le reste au-dessus
function aere() {
  for (const [id, max] of [['aube', .58], ['telecharger', .5]]) {
    const el = $('#' + id), t = $('.titre', el), cap = parseFloat(el.style.getPropertyValue('--cap')), em = parseFloat(getComputedStyle(t).fontSize);
    const dessus = Math.max(...$$('.texte', el).map((e) => e.offsetTop + e.offsetHeight));
    const air = haut ? (id === 'aube' ? .7 : .58) * em : clamp((cap - dessus - em * .93) * .64, em * .2, em * max); t.style.setProperty('--air', air + 'px');
  }
}
function measure() {
  W = innerWidth; H = stage ? mer.clientHeight : innerHeight; S = Math.min(H, rebord.clientHeight || H); const root = racine.style;
  haut = W / H < .8; film = haut ? [780, 1690] : [1600, 1000]; hz = haut ? CAP_M.hz : .684;
  const c1 = haut ? CAP_M.a : [.191, .429, .809, .757], c2 = haut ? CAP_M.b : [.0875, .387, .913, .762];
  $('#aube').style.setProperty('--cap', sy(c1[1]) + 'px'); const f = $('#telecharger').style;
  f.setProperty('--cap', sy(c2[1]) + 'px'); f.setProperty('--bx', sx(c2[0]) + 'px'); f.setProperty('--by', sy(c2[1]) + 'px'); f.setProperty('--bw', sx(c2[2]) - sx(c2[0]) + 'px'); f.setProperty('--bh', sy(c2[3]) - sy(c2[1]) + 'px');
  root.setProperty('--hz', sy(hz) + 'px');
  aere();
  if (!stage) return;
  $('#piste').style.height = (FIN + 1) * H + 'px';
  D = Math.min(devicePixelRatio || 1, finesse, Math.sqrt(2.8e6 / (W * H))); stage.size(W, H, D);
  $$('.devant').forEach((c) => { c.width = Math.round(W * D); c.height = Math.round(H * D); }); devantN = '';
}

// ── Le film ─────────────────────────────────────────────────────────────────────────────────────────────────────
const CAP_M = { hz: .6015, a: [.133, .5145, .864, .626], b: [.052, .511, .944, .626] };
let pellicule = null, cadrage = null;
async function projeter(secours = essai.has('images')) {
  const c = haut; cadrage = c; const neuf = await ouvrirFilm(stage.gl, c, secours); if (c !== cadrage) return neuf.fermer();
  const vieux = pellicule; pellicule = neuf; vieux?.fermer(); devant.clear(); devantN = ''; chargeDevant();
}
// la capsule passe devant le titre : on la redessine, détourée, par-dessus
const devant = new Map(); let devantN = '';
const DEV = [...Array.from({ length: 13 }, (_, i) => i * 2), ...Array.from({ length: 13 }, (_, i) => 568 + i * 2)];
const chargeDevant = () => { const c = haut; return Promise.all(DEV.filter((n) => !c || n % 4 === 0).map((n) => fetch(`film/${c ? 'm' : 'p'}d${String(n).padStart(4, '0')}.webp`).then((r) => r.ok ? r.blob() : Promise.reject(r.status)).then(createImageBitmap).then((b) => { if (c === haut) { devant.set(n, b); devantN = ''; } }).catch(() => {}))); };
function dessineDevant(f) {
  const pas = haut ? 4 : 2, n = Math.round(f / pas) * pas, id = n <= 24 ? 'aube' : n >= 568 ? 'telecharger' : '', key = id + n; if (key === devantN) return; devantN = key; const la = devant.has(n);
  for (const s of ['aube', 'telecharger']) { const c = $('#' + s + ' .devant'), oui = s === id && la; c.style.display = oui ? '' : 'none'; if (oui) { const x = c.getContext('2d'); x.clearRect(0, 0, c.width, c.height); const k = Math.max(W / film[0], H / film[1]) * D, b = devant.get(n), w = film[0] * k; x.drawImage(b, (c.width - w) / 2, (c.height - film[1] * k) / 2, w, w * b.height / b.width); } }
}

// ── L'île : un ressort pour la forme, un fondu pour le contenu ──────────────────────────────────────────────────
const RELAIS = { f: [.4135, 0, .5865, .0955], m: [.3986, .0194, .6014, .0661] };   // où se trouve la capsule du film à l'image 34
const boites = ILES; let etat = null, mot = null; const F = { w: 0, h: 0, y: 10, vw: 0, vh: 0, vy: 0, tw: 0, th: 0, ty: 10, on: false };
const src = (n) => n === 'logo' ? 'img/wowisland.svg' : `img/ui/ile-${n}.webp`;
function taille(n) {
  if (n === 'logo') { const [x0, y0, x1, y1] = haut ? RELAIS.m : RELAIS.f; return { w: sx(x1) - sx(x0), h: sy(y1) - sy(y0), y: sy(y0), z: 1 }; }
  const b = boites[n === 'heure' ? '0648' : n]; if (!b) return { w: 0, h: 0, y: 10, z: 1 }; const z = Math.min(1.12, (W - 24) / b[2], (H * .72) / b[3], b[3] > 200 ? H / 900 : 9, H < 500 ? .66 : 9); return { w: b[2] * z, h: b[3] * z, y: 10, z };
}
function poseIle(s) {
  let n = ''; for (const [a, k] of ILE) if (s >= a) n = k; if (haut && n === 'musique') n = 'paroles';
  if (mot) { if (n === mot.n && performance.now() < mot.fin) return; mot = null; etat = 'mot'; racine.classList.remove('parle'); }
  if (n === etat) return; const avant = etat; etat = n;
  const t = taille(n), sec = !avant && n === 'logo'; F.on = !!n;
  if (n) { F.tw = t.w; F.th = t.h; F.ty = t.y; if (!avant && !sec) { F.w = 60; F.h = 30; F.y = -44; } } else { F.tw = 60; F.th = 30; F.ty = -60; }
  if (sec) Object.assign(F, { w: t.w, h: t.h, y: t.y, vw: 0, vh: 0, vy: 0 });
  $$('i', ile).forEach((e) => { e.classList.add('sort'); setTimeout(() => e.remove(), 260); });
  if (!n) return;
  const i = document.createElement('i'), b = boites[n]; if (n === 'heure') { i.className = 'horloge'; i.textContent = hh.textContent; i.style.cssText = `width:${t.w}px;height:${t.h}px;margin-left:${-t.w / 2}px;font-size:${t.h * .42}px;line-height:${t.h}px`; } else i.style.cssText = n === 'logo' ? `width:100%;height:100%;left:0;background:url(${src(n)}) center/100% 100%` : `width:${t.w}px;height:${t.h}px;margin-left:${-t.w / 2}px;background-image:url(${src(n)});background-size:${b[4] * t.z}px ${b[5] * t.z}px;background-position:${-b[0] * t.z}px ${-b[1] * t.z}px`;
  if (!sec) i.classList.add('entre'); ile.append(i); requestAnimationFrame(() => requestAnimationFrame(() => i.classList.remove('entre')));
}
// ce que l'île dit elle-même, quand on touche au bouton de la fin
function dire(titre, ligne, icone) {
  const l = Math.min(ligne.length > 44 ? 396 : ligne.length * 7.4 + 112, W - 20), haute = ligne.length > 44 ? 88 : 74, i = document.createElement('i'); i.className = 'mot entre';
  i.innerHTML = `<svg viewBox="0 0 24 24"><path d="${icone}"/></svg><span></span>`; const t = $('span', i); t.textContent = titre; const p = document.createElement('small'); p.textContent = ligne; t.append(p);
  $('#voix').textContent = titre + '. ' + ligne; $$('i', ile).forEach((e) => { e.classList.add('sort'); setTimeout(() => e.remove(), 260); }); ile.append(i); requestAnimationFrame(() => requestAnimationFrame(() => i.classList.remove('entre')));
  racine.classList.add('parle');
  if (!stage) { ile.classList.add('dit'); ile.style.width = l + 'px'; ile.style.height = haute + 'px'; clearTimeout(dire.fin); dire.fin = setTimeout(() => { ile.classList.remove('dit'); racine.classList.remove('parle'); }, 9000); return; }
  if (!F.on) { F.w = 60; F.h = 30; F.y = -44; } Object.assign(F, { on: true, tw: l, th: haute, ty: 10 }); mot = { n: etat || '', fin: performance.now() + 9000 };
}
let bouge = true;   // vrai tant que l'île change de forme
function ressort(dt) {
  bouge = Math.abs(F.tw - F.w) + Math.abs(F.th - F.h) + Math.abs(F.ty - F.y) + Math.abs(F.vw) * .02 > .4;
  for (let k = 0; k < 2; k++) for (const [v, x, t, K, C] of [['vw', 'w', 'tw', 250, 23], ['vh', 'h', 'th', 290, 25], ['vy', 'y', 'ty', 250, 27]]) { F[v] += (K * (F[t] - F[x]) - C * F[v]) * dt / 2; F[x] += F[v] * dt / 2; }
  const w = Math.max(0, F.w), h = Math.max(0, F.h);
  ile.style.width = w + 'px'; ile.style.height = h + 'px'; ile.style.top = F.y + 'px'; ile.style.borderRadius = Math.min(h / 2, 34 + Math.max(0, h - 90) * .02) + 'px'; ile.style.opacity = F.on || F.y > -40 ? 1 : 0;
}

// ── La barre ────────────────────────────────────────────────────────────────────────────────────────────────────
const [hj, , hh] = [$('.jour'), 0, $('.h')], [d1] = $$('.date i'), met = $('.meteo'), deg = $('.meteo b');
const chaps = $$('.applis a'), accueil = $('.accueil'); let dernier = '';
function poseBarre(s) {
  const m = along(MINUTE, s), t = Math.floor(m) % 1440, txt = String(Math.floor(t / 60)).padStart(2, '0') + ':' + String(t % 60).padStart(2, '0');
  let on = 'aube'; for (const c of secs) if (s >= (c.k[0] + c.k[1]) / 2) on = c.id;
  const key = txt + on; if (key === dernier) return; dernier = key;
  hh.textContent = txt; for (const e of $$('.horloge', ile)) e.textContent = txt; hj.textContent = m < 1440 ? '14' : '15'; d1.textContent = m < 1440 ? 'jeu' : 'ven'; deg.textContent = Math.round(along(DEGRE, m)) + '°'; met.classList.toggle('nuit', m > 1235 && m < 1800);
  let ciel = CIEL[0][1]; for (const [t0, c] of CIEL) if (m >= t0) ciel = c; if (ciel !== poseBarre.ciel) { poseBarre.ciel = ciel; $('meta[name=theme-color]').content = ciel; }
  accueil.classList.toggle('ici', on === 'aube'); nav.dataset.ici = on; let passe = on !== 'aube';
  for (const a of chaps) { const me = a.hash === '#' + on; a.classList.toggle('ici', me); if (me) { a.setAttribute('aria-current', 'step'); passe = false; } else a.removeAttribute('aria-current'); a.classList.toggle('vu', !me && (passe || on === 'telecharger')); }
}
const G0 = 97, G1 = 5165;  // le corps de la barre dans l'image, à 4 px par pixel
function verre(s) {
  const r = nav.getBoundingClientRect(), g = ramp(s, 3.75, 4.25) - ramp(s, 4.88, 5.25);
  const base = { x: r.left + r.width / 2, y: r.top + r.height / 2, w: r.width, h: r.height, r: 23, rim: 19, bend: 30, blur: 3.2, tint: [.10, .10, .14, .34] };
  nav.style.opacity = 1 - clamp(g * 4); nav.style.pointerEvents = g > .2 ? 'none' : '';
  geante.style.opacity = clamp((g - .22) * 2.4);
  if (g <= 0) return base;
  const h = clamp(W * .13, 108, S * .24), K = h / 208, gauche = mix(-1350 * K, W - (G1 + 40) * K, ramp(s, 3.9, 5.1)) , cx = gauche + (G0 + G1) / 2 * K, y = haut ? S * .652 - (H - S) * .2 : H * .652;
  const o = { x: mix(base.x, cx, g), y: mix(base.y, y, g), w: mix(base.w, (G1 - G0) * K, g), h: mix(base.h, h, g) }, k = o.h / 208;
  geante.style.transform = `translate(${o.x - (G0 + G1) / 2 * k}px,${o.y - 167 * k}px) scale(${k})`;
  return { ...o, r: mix(23, h * .385, g), rim: mix(19, h * .29, g), bend: mix(30, h * .42, g), blur: mix(3.2, 1.5, g), tint: [.05, .07, .11, mix(.34, .14, g)] };
}

// ── Le lagon et l'archipel : un autre monde, qu'on regarde à travers l'île ──────────────────────────────────────
let tire = [0, 0], tirage = null;
archipel.addEventListener('pointerdown', (e) => { tirage = [e.clientX - tire[0], e.clientY - tire[1]]; archipel.classList.add('tire'); archipel.setPointerCapture(e.pointerId); });
archipel.addEventListener('pointermove', (e) => { if (tirage) tire = [clamp(e.clientX - tirage[0], -900, 900), clamp(e.clientY - tirage[1], -600, 600)]; });
for (const n of ['pointerup', 'pointercancel']) archipel.addEventListener(n, () => { tirage = null; archipel.classList.remove('tire'); });
function autreMonde(s) {
  const p = ramp(s, 3.08, 3.72) - ramp(s, 6.95, 7.5); if (p <= 0) { archipel.style.visibility = 'hidden'; return { portal: null, lagoon: 1, sink: 1, cam: [1420, 800, 1] }; }
  const q = p * p * (.4 + .6 * p), w = mix(F.w, W * 1.75, q), h = mix(F.h, H * 2, q), haut0 = mix(F.y, -H * .5, q), portal = { x: W / 2, y: haut0 + h / 2, w, h, r: Math.min(w, h) / 2 * (p > .98 ? .5 : 1) };
  const lagoon = 1 - ramp(s, 4.98, 5.4), base = clamp(Math.min(W / 1440, H / 900) * 1, .62, 1.6), u = ramp(s, 5.02, 5.68), z = base * mix(2.6, 1, u), t = ramp(s, 6, 6.95);
  if (s < 5.2 || s > 7.6) tire = [tire[0] * .9, tire[1] * .9];
  const bord = (v, demi, max) => demi * 2 >= max ? max / 2 : clamp(v, demi, max - demi);   // jamais au-delà de la carte
  const cam = [bord(mix(mix(1010, haut ? 1180 : 1420, u), haut ? 2060 : 1960, t) - tire[0] / z, W / 2 / z, CARTE[0]), bord(mix(mix(1130, haut ? 960 : Math.max(800, 1144 - (H / 2 - 96) / base), u), 1230, t) - tire[1] / z, H / 2 / z, CARTE[1]), z];
  const vu = lagoon < 1; archipel.style.visibility = vu ? 'visible' : 'hidden';
  if (vu) { const tr = `translate(${W / 2 - cam[0] * z}px,${H / 2 - cam[1] * z}px) scale(${z})`; monde.style.transform = tr; monde.style.opacity = ease((.8 - lagoon) / .55); archipel.style.pointerEvents = s > 5.5 && s < 6.9 ? 'auto' : 'none';
    archipel.style.clipPath = p < 1 ? `inset(${portal.y - h / 2}px ${W - portal.x - w / 2}px ${H - portal.y - h / 2}px ${portal.x - w / 2}px round ${portal.r}px)` : ''; }
  return { portal, lagoon, sink: mix(.42, 1, lagoon), cam };
}

// ── Les titres s'étirent comme l'île ────────────────────────────────────────────────────────────────────────────
let naissance = 0;
function titres(s, now, mondeB) {
  for (const c of secs) {
    const [a, b, d, e] = c.k, i = c.id === 'aube' ? 1 - Math.pow(1 - clamp((now - naissance) / 1300), 4) : ramp(s, a, b), o = ramp(s, d, e), v = i * (1 - o), vu = v > .002;
    if (c.vu !== vu) { c.vu = vu; c.el.classList.toggle('vue', vu); } if (!vu) continue;
    const w = Math.round(mix(40, 130, c.id === 'aube' ? i * (1 - o) : Math.min(i, 1 - o)) * 2) / 2; if (w !== c.w) { c.w = w; c.t.style.setProperty('--w', w); }
    c.t.style.opacity = clamp(v * 1.6 - .1);
    for (const x of $$('.texte,.monument', c.el)) x.style.opacity = clamp(v * 2.2 - 1.2);
    if (c.id === 'outils') { const [X, Y, z] = mondeB.cam, k = haut ? .76 : 1; c.t.style.transform = `translate(${W / 2 + ((haut ? 905 : 780) - X) * z}px,${H / 2 + ((haut ? 1120 : 994) - Y) * z}px) scale(${z * k})`; }
  }
}

// ── La boucle ───────────────────────────────────────────────────────────────────────────────────────────────────
const lum = [-.45, -.89], vise = [-.45, -.89];
addEventListener('pointermove', (e) => { const x = e.clientX / W - .5, y = e.clientY / H - 1.15, l = Math.hypot(x, y) || 1; vise[0] = x / l; vise[1] = y / l; }, { passive: true });
let s = 0, avant = 0, debut = 0, fige = null, manuel = false, geste = 0, dessin = 0, lent = 0, images = 0;
for (const n of ['scroll', 'pointermove', 'pointerdown', 'keydown', 'touchmove']) addEventListener(n, () => { geste = performance.now(); }, { passive: true });
const but = () => clamp(scrollY / H, 0, FIN);
function tick(now) {
  if (!manuel) requestAnimationFrame(tick);
  const repos = !bouge && now - geste > 1500 && s === but() && now - naissance > 1800;
  if (repos && !manuel && now - dessin < 31) return;                                  // rien ne bouge que l'eau : trente images par seconde lui suffisent
  const ecoule = now - dessin; dessin = now;
  if (!repos && !manuel && ecoule < 200 && now - naissance > 4000) { images++; if (ecoule > 24) lent++;                                          // machine à la peine : une toile un peu moins fine
    if (images >= 150) { if (lent > 75 && D > .75) { finesse = Math.max(.75, D - .25); measure(); } images = lent = 0; } }
  const dt = Math.max(0, Math.min(.034, (now - avant) / 1000 || .016)); avant = now; if (!debut) debut = now;
  const c = fige ?? but(); s = fige !== null || Math.abs(c - s) > 2.5 ? c : s + (c - s) * (1 - Math.exp(-dt * 9)); if (Math.abs(c - s) < .0004) s = c;
  lum[0] += (vise[0] - lum[0]) * .06; lum[1] += (vise[1] - lum[1]) * .06;
  if (pellicule?.enPanne) { pellicule.enPanne = false; projeter(true); }
  const f = along(IMAGE, s) * 2, im = pellicule?.image(f); poseIle(s); ressort(dt); poseBarre(s);
  const m = autreMonde(s); titres(s, now, m); if (im) dessineDevant(im.n);
  stage.draw({ a: im?.a, b: im?.b, mix: im?.mix || 0, bgr: im?.bgr, time: (now - debut) / 1000, film, horizon: hz, mapSize: CARTE, light: lum, glass: [verre(s)], ...m });
  if (im && !tick.peint) { tick.peint = true; racine.classList.add('peint'); }
}
function va(id, doux = true) { const c = SCENE[id]; if (!c) return false; scrollTo({ top: c[4] * H, behavior: doux ? 'smooth' : 'instant' }); return true; }

const DESCENDRE = 'M12 4v10m0 0-4-4m4 4 4-4M5 16v2.5A1.5 1.5 0 0 0 6.5 20h11a1.5 1.5 0 0 0 1.5-1.5V16', COPIER = 'M9 9h10v11H9zM5 15V4h10', bouton = $('.monument');
// ── Le bouton : un .exe ne sert à rien sur un téléphone, alors il s'envoie le lien ──────────────────────────────
const ua = navigator.userAgent, telephone = /Android|iPhone|iPad|iPod/.test(ua) || (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1);
if (telephone) {
  $('b', bouton).textContent = 'Envoyer'; $('small', bouton).textContent = 'le lien à mon PC'; bouton.setAttribute('aria-label', 'Envoyer le lien de WowIsland à mon PC');
  bouton.addEventListener('click', async (e) => { e.preventDefault(); const url = 'https://wowisland.netlify.app/'; try { if (navigator.share) await navigator.share({ title: 'WowIsland', url }); else { await navigator.clipboard.writeText(url); dire('Lien copié', 'Ouvre-le sur ton PC', COPIER); } } catch (x) { if (x.name !== 'AbortError') dire('wowisland.netlify.app', 'Ouvre cette adresse sur ton PC', COPIER); } });
} else {
  if (!/Windows/.test(ua)) $('small', bouton).textContent = 'Pour Windows 10 et 11';
  bouton.addEventListener('click', () => dire('WowIsland.exe arrive', 'Si Windows hésite : Informations complémentaires, puis Exécuter quand même', DESCENDRE));
}
matchMedia('(prefers-reduced-motion: reduce)').addEventListener?.('change', () => location.reload());

if (stage) {
  addEventListener('click', (e) => { const a = e.target.closest?.('a[href^="#"]'); if (a && va(a.hash.slice(1))) { e.preventDefault(); history.replaceState(0, '', a.hash); } });
  addEventListener('hashchange', () => va(location.hash.slice(1), false));
  addEventListener('focusin', (e) => { const x = e.target.closest?.('section'); if (x && !x.classList.contains('vue')) va(x.id, false); });   // au clavier, la scène suit le lien
  history.scrollRestoration = 'manual';
  monde.style.width = CARTE[0] + 'px'; monde.style.height = CARTE[1] + 'px';
  measure(); addEventListener('resize', () => { if (innerWidth === W && mer.clientHeight === H) return; const c = s, h = haut; measure(); scrollTo(0, c * H); etat = null; $$('i', ile).forEach((e) => e.remove()); poseIle(c); if (haut !== h) projeter(); });
  mer.addEventListener('webglcontextlost', (e) => e.preventDefault()); mer.addEventListener('webglcontextrestored', () => location.reload());
  if (location.hash) va(location.hash.slice(1), false);
  const pret = projeter().catch(() => projeter(true));
  // la mer d'abord ; la carte et ses panneaux ensuite, sans gêner la première image
  const suite = () => { const map = new Image(); map.src = 'img/carte.webp'; map.decode().then(() => stage.map(map), () => {});
    for (const p of PANNEAUX) { const i = new Image(); i.src = `img/ui/p-${p.n}.webp`; i.alt = ''; i.style.cssText = `left:${p.img[0]}px;top:${p.img[1]}px;width:${p.img[2]}px;height:${p.img[3]}px`; monde.append(i); }
    for (const n of Object.keys(boites)) if (ILE.some(([, k]) => k === n) || n === 'paroles') new Image().src = src(n); };
  const attendre = (p, ms) => Promise.race([p, new Promise((r) => setTimeout(r, ms))]);
  await attendre(Promise.all([pret, document.fonts?.load('600 100px "Google Sans Flex"').catch(() => {})]), 1600);
  naissance = performance.now(); racine.classList.add('pret'); requestAnimationFrame(tick); suite();
  if (essai.has('essai')) window.__ile = { va, dire, petit: (h) => { rebord.style.height = h + 'px'; measure(); }, fixe: (v) => { fige = v; if (v !== null) scrollTo(0, v * H); }, get s() { return s; }, get etat() { return { ...pellicule?.etat, D, lent }; }, exact: () => pellicule?.exact(along(IMAGE, s) * 2),
    async filme(v, t) { if (!manuel) { manuel = true; naissance = 0; debut = .001; avant = t - 33; } fige = v; const f = along(IMAGE, v) * 2; for (let k = 0; k < 200; k++) { pellicule?.image(f); if (pellicule?.exact(f)) break; await new Promise((r) => setTimeout(r, 5)); } tick(t); } };
} else {
  // la page telle quelle : la barre suit la lecture
  const suit = () => { const k = clamp(Math.round(scrollY / innerHeight), 0, secs.length - 1); poseBarre((secs[k].k[1] + secs[k].k[2]) / 2 + (k === 9 ? -30 : 0)); };
  measure(); poseBarre(0); suit(); addEventListener('scroll', suit, { passive: true }); addEventListener('resize', measure);
}
document.fonts?.ready.then(() => aere());
