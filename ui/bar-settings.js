/* Paramètres de la barre : chaque réglage s'applique tout de suite à la vraie barre (évènement « bar-prefs »). */
"use strict";

const TAURI = window.__TAURI__;
const DEMO = !TAURI;
const invoke = DEMO ? (c, a) => demoInvoke(c, a) : TAURI.core.invoke;
const listen = DEMO ? () => Promise.resolve(() => {}) : TAURI.event.listen;
const emit = DEMO ? () => {} : (n, p) => TAURI.event.emit(n, p);
const T = BT;
const LOC = BAR_FR ? "fr-FR" : undefined;
const $ = (s) => document.querySelector(s);
const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
const keyOf = (p) => (p || "").toLowerCase();

const S = { p: barMerge(null), size: "l", autohide: false, hide_native: true, pins: [], icons: {}, page: "layout", sel: null, wall: null, wx: null, found: null };

const I = {
  close: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="m6.5 6.5 11 11M17.5 6.5l-11 11"/></svg>',
  left: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="m14.5 6-6 6 6 6"/></svg>',
  right: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="m9.5 6 6 6-6 6"/></svg>',
  plus: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>',
  edit: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="14" width="18" height="6.5" rx="2"/><path d="M7 10V6.5M12 10V4M17 10V7.5"/></svg>',
  reset: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 12a7.5 7.5 0 1 0 2.2-5.3"/><path d="M4.5 4.5v4h4"/></svg>',
  grip: '<svg viewBox="0 0 24 24" fill="currentColor"><circle cx="9" cy="6" r="1.6"/><circle cx="15" cy="6" r="1.6"/><circle cx="9" cy="12" r="1.6"/><circle cx="15" cy="12" r="1.6"/><circle cx="9" cy="18" r="1.6"/><circle cx="15" cy="18" r="1.6"/></svg>',
  hand: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 11V5.5a1.5 1.5 0 0 1 3 0V11M12 10V4.5a1.5 1.5 0 0 1 3 0V11M15 10.5V6.5a1.5 1.5 0 0 1 3 0V14a7 7 0 0 1-7 7h-.5a6 6 0 0 1-5-2.7L3.8 15a1.5 1.5 0 0 1 2.4-1.8L9 15.5V8.5a1.5 1.5 0 0 1 3 0"/></svg>',
  download: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11M7 10l5 5 5-5M5 20h14"/></svg>',
};

const PAGES = [
  ["layout", "Disposition", "Layout", "Place chaque élément où tu veux sur la barre.", "Put every item wherever you want on the bar.", ["#5cc8ff", "#1a7fe8", '<rect x="2.5" y="14" width="19" height="6" rx="2.2" fill="currentColor" stroke="none"/><path d="M6 10V6M12 10V3.5M18 10V7"/>']],
  ["widgets", "Widgets", "Widgets", "Ajoute ou retire des widgets, choisis leur style.", "Add or remove widgets, pick their style.", ["#bf5af2", "#8a2fd0", '<rect x="3.5" y="3.5" width="7.5" height="7.5" rx="2"/><rect x="13" y="3.5" width="7.5" height="7.5" rx="2"/><rect x="3.5" y="13" width="7.5" height="7.5" rx="2"/><path d="M16.75 13.5v6.5M13.5 16.75H20"/>']],
  ["look", "Apparence", "Appearance", "Le verre, les couleurs, la forme et la taille.", "Glass, colors, shape and size.", ["#ff375f", "#d0204a", '<path d="M12 3.5s6 6.4 6 10.5a6 6 0 0 1-12 0c0-4.1 6-10.5 6-10.5z"/><path d="M9.5 14.5a2.6 2.6 0 0 0 2.5 2.5"/>']],
  ["behavior", "Comportement", "Behavior", "Masquage, aperçus des fenêtres, barre de Windows.", "Auto-hide, window previews, Windows taskbar.", ["#8e8e93", "#5a5a60", '<path d="M4 6h9M17 6h3M4 12h3M11 12h9M4 18h11M19 18h1"/><circle cx="15" cy="6" r="2"/><circle cx="9" cy="12" r="2"/><circle cx="17" cy="18" r="2"/>']],
  ["weather", "Météo", "Weather", "Ta ville et l'unité des températures.", "Your city and temperature unit.", BAR_ICONS.weather],
  ["clock", "Heure et date", "Time & date", "Format de l'heure, de la date et horloges du monde.", "Time and date format, world clocks.", BAR_ICONS.clock],
  ["pins", "Applis épinglées", "Pinned apps", "Les applis lancées d'un clic depuis la barre.", "Apps launched with one click from the bar.", BAR_ICONS.pins],
];
const tileOf = (ic, size) => `<span class="tile" style="--c1:${ic[0]};--c2:${ic[1]};width:${size}px;height:${size}px;border-radius:${Math.round(size * 0.27)}px"><svg viewBox="0 0 24 24" width="${Math.round(size * 0.6)}" height="${Math.round(size * 0.6)}" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">${ic[2]}</svg></span>`;

/* ====================== enregistrement ====================== */

let saveT = 0, dirtyAt = 0;
function save(now) {
  dirtyAt = Date.now();
  clearTimeout(saveT);
  const go = () => invoke("bar_prefs_set", { prefs: S.p }).catch(() => {});
  if (now) go();
  else saveT = setTimeout(go, 70);
}
function opt(key, value) {
  S[key] = value;
  invoke("bar_opt_set", { key, value }).catch(() => {});
}
function getPath(o, path) { return path.split(".").reduce((a, k) => (a == null ? a : a[k]), o); }
function setPath(o, path, v) {
  const ks = path.split(".");
  let a = o;
  for (const k of ks.slice(0, -1)) { if (a[k] == null || typeof a[k] !== "object") a[k] = {}; a = a[k]; }
  a[ks[ks.length - 1]] = v;
}
function parseVal(s) {
  if (s === "true") return true;
  if (s === "false") return false;
  if (s !== "" && !isNaN(+s) && !/^#/.test(s)) return +s;
  return s;
}

/* ====================== briques ====================== */

const row = (t, d, end) => `<div class="row"><div><div class="t">${t}</div>${d ? `<div class="d">${d}</div>` : ""}</div><div class="end">${end}</div></div>`;
const sw = (path, on, extra = "") => `<label class="sw"><input type="checkbox" data-set="${path}" ${on ? "checked" : ""} ${extra}><span></span></label>`;
const swOpt = (key, on) => `<label class="sw"><input type="checkbox" data-opt="${key}" ${on ? "checked" : ""}><span></span></label>`;
function seg(path, cur, opts, attr = "data-set") {
  return `<div class="seg">` + opts.map(([v, label]) => `<button ${attr}="${path}" data-val="${esc(v)}" class="${String(cur) === String(v) ? "on" : ""}">${label}</button>`).join("") + `</div>`;
}
function slider(path, min, max, step, unit, fmt) {
  const v = +getPath(S.p, path);
  const p = ((v - min) / (max - min)) * 100;
  return `<input type="range" data-set="${path}" min="${min}" max="${max}" step="${step}" value="${v}" style="--p:${p}%" data-unit="${unit}"><span class="val">${fmt ? fmt(v) : v + unit}</span>`;
}
const hero = (pg) => `<div class="hero">${tileOf(pg[5], 50)}<div><h1>${T(pg[1], pg[2])}</h1><p>${T(pg[3], pg[4])}</p></div></div>`;
const gh = (t, r = "") => `<div class="gh">${t}${r ? `<span class="r">${r}</span>` : ""}</div>`;
const nameOf = (id) => {
  const k = barKind(id);
  if (k === "pin") return pinName(id.slice(4));
  if (k === "pins") return T("Applis épinglées", "Pinned apps");
  if (k === "flex") return T("Espace élastique", "Flexible space");
  if (k === "gap") return T("Espace fixe", "Fixed space");
  if (k === "div") return T("Séparateur", "Divider");
  const c = BAR_CATALOG[k];
  return c ? T(...c.name) : id;
};
const descOf = (id) => {
  const k = barKind(id);
  if (k === "pin") return T("Appli épinglée · clic : lancer ou afficher", "Pinned app · click: launch or show");
  if (k === "flex") return T("Prend toute la place libre : pousse ce qui suit vers la droite", "Takes all free room: pushes what follows to the right");
  if (k === "gap") return T("Un petit vide entre deux éléments", "A small gap between two items");
  if (k === "div") return T("Un trait fin pour séparer des groupes", "A thin line to separate groups");
  const c = BAR_CATALOG[k];
  return c ? T(...c.desc) : "";
};

/* icônes des applis épinglées */
function loadIcon(path) {
  const k = keyOf(path);
  if (k in S.icons) return;
  S.icons[k] = undefined;
  invoke("bar_icon", { exe: path, id: null }).then((r) => { S.icons[k] = r || null; render(); }).catch(() => (S.icons[k] = null));
}
function pinName(k) {
  const ic = S.icons[k];
  if (ic && ic.name) return ic.name;
  const p = S.pins.find((x) => keyOf(x) === k) || k;
  return p.split(/[\\!]/).pop().replace(/\.(exe|lnk)$/i, "");
}
function pinFace(k, cls = "") {
  const p = S.pins.find((x) => keyOf(x) === k);
  if (p) loadIcon(p);
  const ic = S.icons[k];
  return ic && ic.icon ? `<img class="${cls}" src="${ic.icon}" alt="">` : `<span class="ph ${cls}">${esc((pinName(k)[0] || "?").toUpperCase())}</span>`;
}

/* ====================== pages ====================== */

function pageLayout(pg) {
  const list = barFinal(S.p.items, S.pins);
  if (S.sel && !list.includes(S.sel)) S.sel = null;
  const chips = list.map((id) => {
    const k = barKind(id);
    const sel = S.sel === id ? " sel" : "";
    if (k === "flex" || k === "gap" || k === "div") return `<div class="chip sp ${k}${sel}" data-sid="${esc(id)}" data-pick="${esc(id)}" title="${esc(nameOf(id))}"></div>`;
    if (k === "pin") return `<div class="chip${sel}" data-sid="${esc(id)}" data-pick="${esc(id)}" title="${esc(nameOf(id))}">${pinFace(id.slice(4))}</div>`;
    const wide = ["apps", "media", "temp", "weather", "clock", "claude", "sysgraph", "progress", "world"].includes(k) ? " wide" : "";
    return `<div class="chip${wide}${sel}" data-sid="${esc(id)}" data-pick="${esc(id)}" title="${esc(nameOf(id))}">${barTile(k === "apps" ? "apps" : k, 24)}</div>`;
  }).join("");
  let h = hero(pg);
  h += `<div class="stage" id="stage"${S.wall ? ` style="background-image:url('${S.wall}')"` : ""}><div class="zones"><span>${T("Gauche", "Left")}</span><span>${T("Centre", "Center")}</span><span>${T("Droite", "Right")}</span></div><div class="strip" data-sort="items" data-axis="x">${chips}</div></div>`;
  h += `<div class="box" style="margin-top:12px">${inspector()}</div>`;
  h += `<div class="note">${T("Glisse un élément pour le déplacer, clique pour le régler. Tu peux aussi faire glisser directement sur la vraie barre, à tout moment.", "Drag an item to move it, click to adjust it. You can also drag directly on the real bar, any time.")}</div>`;
  h += gh(T("Ajouter", "Add"));
  h += `<div class="box">` +
    row(T("Espaces et séparateurs", "Spaces and dividers"), T("Ajoutés après l'élément choisi (ou à côté des applis).", "Added after the selected item (or next to the apps)."),
      `<button class="btn" data-act="add" data-kind="flex">${I.plus}${T("Élastique", "Flexible")}</button><button class="btn" data-act="add" data-kind="gap">${I.plus}${T("Fixe", "Fixed")}</button><button class="btn" data-act="add" data-kind="div">${I.plus}${T("Trait", "Line")}</button>`) +
    row(T("Widgets", "Widgets"), T("Météo, musique, système, heure, Claude…", "Weather, music, system, time, Claude…"), `<button class="btn" data-go="widgets">${T("Parcourir", "Browse")}</button>`) +
    `</div>`;
  h += gh(T("Options", "Options"));
  h += `<div class="box">` +
    row(T("Centrer le groupe du milieu", "Center the middle group"), T("Ce qui est entre les deux espaces élastiques reste au centre de l'écran, comme sur Windows 11.", "What sits between the two flexible spaces stays centered on screen, like Windows 11."), sw("center", S.p.center)) +
    row(T("Modifier sur la barre", "Edit on the bar"), T("Les éléments frétillent : glisse-les, sors-les de la barre vers le haut pour les retirer.", "Items wiggle: drag them, pull them up off the bar to remove them."), `<button class="btn" data-act="editbar">${I.edit}${T("Modifier", "Edit")}</button>`) +
    row(T("Disposition par défaut", "Default layout"), "", `<button class="btn danger" data-act="resetLayout">${I.reset}${T("Rétablir", "Restore")}</button>`) +
    `</div>`;
  return h;
}
function inspector() {
  const id = S.sel;
  if (!id) return `<div class="insp empty">${I.hand}<span>${T("Clique sur un élément de la barre ci-dessus pour le régler.", "Click an item on the bar above to adjust it.")}</span></div>`;
  const k = barKind(id);
  const face = k === "pin" ? pinFace(id.slice(4)) : barTile(k, 38);
  const c = BAR_CATALOG[k];
  const fixed = c && c.fixed;
  let acts = `<button class="btn ico" data-act="move" data-dir="-1" title="${T("Vers la gauche", "Move left")}">${I.left}</button><button class="btn ico" data-act="move" data-dir="1" title="${T("Vers la droite", "Move right")}">${I.right}</button>`;
  if (!fixed) acts += `<button class="btn danger" data-act="remove">${k === "pin" ? T("Désépingler", "Unpin") : T("Retirer", "Remove")}</button>`;
  let h = `<div class="insp">${face}<div class="tx"><b>${esc(nameOf(id))}</b><span>${esc(descOf(id))}</span></div><div class="acts">${acts}</div></div>`;
  if (c && c.variants) h += `<div class="vars">${seg("variants." + k, S.p.variants[k] || c.variants[0][0], c.variants.map(([v, fr, en]) => [v, T(fr, en)]))}</div>`;
  return h;
}

function pageWidgets(pg) {
  const list = barFinal(S.p.items, S.pins);
  let h = hero(pg);
  for (const [cat, fr, en] of BAR_CATS) {
    const ids = Object.keys(BAR_CATALOG).filter((id) => BAR_CATALOG[id].cat === cat);
    h += gh(T(fr, en));
    h += `<div class="wgrid">`;
    for (const id of ids) {
      const w = BAR_CATALOG[id];
      const on = list.includes(id);
      let v = "";
      if (on && w.variants) v = seg("variants." + id, S.p.variants[id] || w.variants[0][0], w.variants.map(([val, a, b]) => [val, T(a, b)]));
      h += `<div class="wcard${on ? " on" : ""}"><div class="top">${barTile(id, 34)}<div class="tx"><b>${esc(T(...w.name))}</b><span>${esc(T(...w.desc))}</span></div><label class="sw"><input type="checkbox" data-widget="${id}" ${on ? "checked" : ""} ${w.fixed ? "disabled" : ""}><span></span></label></div>${v}</div>`;
    }
    h += `</div>`;
  }
  h += `<div class="note">${T("Un widget ajouté se place à droite, devant l'horloge. Déplace-le ensuite où tu veux dans « Disposition » ou directement sur la barre.", "A new widget goes on the right, before the clock. Then move it wherever you like in “Layout” or right on the bar.")}</div>`;
  return h;
}

const ACCENTS = ["#ff375f", "#ff453a", "#ff9f0a", "#ffd60a", "#30d158", "#64d2ff", "#0a84ff", "#5e5ce6", "#bf5af2", "#ffffff"];
const MATS = [["liquid", "Verre liquide", "Liquid glass"], ["clear", "Transparent", "Clear"], ["frost", "Verre dépoli", "Frosted"], ["dark", "Sombre", "Dark"], ["light", "Clair", "Light"]];
const startLogo = (fill) => `<svg class="logo-ic" viewBox="0 0 24 24"><g fill="${fill}"><rect x="3" y="3" width="8.6" height="8.6" rx="1.6"/><rect x="12.4" y="3" width="8.6" height="8.6" rx="1.6"/><rect x="3" y="12.4" width="8.6" height="8.6" rx="1.6"/><rect x="12.4" y="12.4" width="8.6" height="8.6" rx="1.6"/></g></svg>`;
function pageLook(pg) {
  const p = S.p;
  let h = hero(pg);
  h += gh(T("Matière", "Material"));
  h += `<div class="mats">` + MATS.map(([id, fr, en]) => `<button class="mat${p.style === id ? " on" : ""}" data-set="style" data-val="${id}"><span class="pv"${S.wall ? ` style="background-image:url('${S.wall}')"` : ` style="background-image:linear-gradient(135deg,#1b3a7a,#7a2f8f 55%,#e0783a)"`}><span class="mini m-${id}"><i></i><i></i><i></i></span></span>${T(fr, en)}</button>`).join("") + `</div>`;
  const glassy = p.style === "liquid" || p.style === "light";
  h += `<div class="box" style="margin-top:14px">`;
  if (p.style !== "clear") {
    h += row(T("Teinte", "Tint"), T("Opacité du fond de la barre.", "Opacity of the bar background."), slider("tint", 0, 60, 1, " %"));
    h += row(T("Flou", "Blur"), T("Adoucit le fond d'écran vu à travers.", "Softens the wallpaper seen through it."), slider("blur", 0, 20, 1, " px"));
    if (glassy) h += row(T("Réfraction des bords", "Edge refraction"), T("Les bords courbent l'image comme une vraie goutte de verre.", "Edges bend the image like a real drop of glass."), slider("refraction", 0, 100, 1, " %"));
    h += row(T("Reflets du contour", "Rim highlights"), T("Le fil de lumière sur les bords de la barre et des widgets.", "The thin line of light on the edges of the bar and widgets."), slider("rim", 0, 100, 1, " %"));
    h += row(T("Ombre portée", "Drop shadow"), "", sw("shadow", p.shadow));
  } else {
    h += `<div class="row"><div class="d">${T("Transparent : seulement les icônes et les widgets, sans fond. Les capsules restent pour garder les widgets lisibles.", "Clear: just icons and widgets, no background. Capsules stay to keep widgets readable.")}</div></div>`;
  }
  h += row(T("Capsules derrière les widgets", "Capsules behind widgets"), T("Une petite plaque de verre sous chaque widget.", "A small glass plate under each widget."), sw("caps", p.caps));
  h += `</div>`;

  h += gh(T("Forme et taille", "Shape and size"));
  h += `<div class="box">`;
  h += row(T("Forme", "Shape"), "", seg("shape", p.shape, [["full", T("Pleine largeur", "Full width")], ["float", T("Flottante", "Floating")], ["pill", T("Îlot central", "Center island")]]));
  h += row(T("Hauteur", "Height"), T("Grande : bien lisible sur un écran 2K ou 4K.", "Large: easy to read on a 2K or 4K screen."), seg("size", S.size, [["s", T("Compacte", "Compact")], ["m", T("Normale", "Normal")], ["l", T("Grande", "Large")], ["xl", T("Très grande", "Huge")]], "data-opt"));
  h += row(T("Arrondi", "Corner radius"), "", slider("radius", 0, 36, 1, " px"));
  h += row(T("Taille des icônes", "Icon size"), "", slider("icon", 70, 150, 5, " %"));
  h += `</div>`;

  h += gh(T("Couleurs", "Colors"));
  h += `<div class="box">`;
  h += row(T("Couleur d'accent", "Accent color"), T("Indicateur de l'appli active, graphiques, date.", "Active app indicator, graphs, date."),
    `<div class="swatches">` + ACCENTS.map((c) => `<button class="sws${p.accent.toLowerCase() === c ? " on" : ""}" style="--c:${c}" data-set="accent" data-val="${c}" title="${c}"></button>`).join("") +
    `<label class="pick" title="${T("Autre couleur", "Custom color")}"><input type="color" data-set="accent" value="${esc(p.accent)}"></label></div>`);
  h += row(T("Bouton Démarrer", "Start button"), "", seg("logo", p.logo, [["white", startLogo("#fff") + T("Blanc", "White")], ["blood", startLogo("#e0112f") + T("Sang", "Blood")], ["blue", startLogo("#3aa8ff") + T("Bleu", "Blue")], ["accent", startLogo(p.accent) + T("Accent", "Accent")]]));
  h += row(T("Indicateur des applis ouvertes", "Open app indicator"), "", seg("indicator", p.indicator, [["pill", T("Pilule", "Pill")], ["dot", T("Point", "Dot")], ["none", T("Aucun", "None")]]));
  h += `</div>`;
  h += `<div style="margin-top:14px;text-align:right"><button class="btn danger" data-act="resetLook">${I.reset}${T("Rétablir l'apparence", "Restore appearance")}</button></div>`;
  return h;
}

function pageBehavior(pg) {
  const p = S.p;
  let h = hero(pg);
  h += `<div class="box">`;
  h += row(T("Masquer la barre de Windows", "Hide the Windows taskbar"), T("Elle revient automatiquement si tu désactives la barre WowIsland ou quittes l'appli.", "It comes back automatically if you turn off the WowIsland bar or quit the app."), swOpt("hide_native", S.hide_native));
  h += row(T("Masquer automatiquement", "Auto-hide"), T("La barre se range et ressort quand la souris touche le bas de l'écran.", "The bar tucks away and comes back when the mouse hits the bottom of the screen."), swOpt("autohide", S.autohide));
  h += row(T("Barre sur tous les écrans", "Bar on every screen"), T("Une barre identique en bas de chaque écran branché.", "The same bar at the bottom of every connected screen."), sw("allMonitors", p.allMonitors !== false));
  if (p.allMonitors !== false) h += row(T("Fenêtres de cet écran seulement", "Only this screen's windows"), T("Chaque barre ne montre que les fenêtres ouvertes sur son écran (les épingles restent partout).", "Each bar only shows the windows open on its own screen (pins stay everywhere)."), sw("monitorWindows", !!p.monitorWindows));
  h += row(T("Bouton Rechercher", "Search button"), T("Notre recherche (applis, paramètres, web) ou celle de Windows.", "Our search (apps, settings, web) or the Windows one."), seg("searchMode", p.searchMode || "wow", [["wow", "WowIsland"], ["windows", "Windows"]]));
  h += `</div>`;
  h += gh(T("Aperçus des fenêtres", "Window previews"));
  h += `<div class="box">`;
  h += row(T("Aperçu au survol", "Preview on hover"), T("Laisse la souris sur une appli ouverte pour voir ses fenêtres en direct et choisir la bonne.", "Rest the mouse on an open app to see its windows live and pick the right one."), sw("previews", p.previews));
  if (p.previews) h += row(T("Délai avant l'aperçu", "Delay before preview"), "", slider("previewDelay", 0, 1200, 50, " ms"));
  h += `</div>`;
  h += `<div class="note">${T("Clic sur une appli : l'ouvrir ou l'afficher · clic molette ou Maj+clic : nouvelle fenêtre · Ctrl+Maj+clic : en administrateur · clic droit : épingler, fermer, terminer la tâche · molette sur le son : volume · clic droit sur la barre : ces paramètres.", "Click an app: open or show it · middle-click or Shift+click: new window · Ctrl+Shift+click: as administrator · right-click: pin, close, end task · wheel on sound: volume · right-click the bar: these settings.")}</div>`;
  return h;
}

function pageWeather(pg) {
  const w = S.p.weather;
  let h = hero(pg);
  h += `<div class="box">`;
  if (w.lat != null) {
    const n = S.wx && S.wx.current;
    const info = n ? wxInfo(n.weather_code, !!n.is_day) : null;
    h += `<div class="city">${info ? wxIcon(info.icon, 46) : wxIcon("sunCloud", 46)}<div><b>${n ? Math.round(n.temperature_2m) + "°" : "–"}</b><span>${esc(w.name)}${info ? " · " + esc(info.label) : ""}</span></div></div>`;
  } else {
    h += `<div class="row"><div><div class="t">${T("Aucune ville choisie", "No city chosen")}</div><div class="d">${T("Cherche ta ville ci-dessous.", "Search for your city below.")}</div></div></div>`;
  }
  h += `</div>`;
  h += gh(T("Changer de ville", "Change city"));
  h += `<div class="box"><div class="search"><input type="text" id="wq" placeholder="${T("Paris, Lyon, Casablanca…", "London, New York, Tokyo…")}" autocomplete="off" spellcheck="false"></div><div id="wres">${wxResults()}</div></div>`;
  h += gh(T("Unités", "Units"));
  h += `<div class="box">` + row(T("Température", "Temperature"), "", seg("weather.unit", w.unit, [["c", "°C"], ["f", "°F"]])) + `</div>`;
  h += `<div class="note">${T("Données Open-Meteo, sans compte. Seule la position de la ville choisie est envoyée, rafraîchie toutes les 15 minutes quand un widget météo est sur la barre.", "Open-Meteo data, no account. Only the chosen city's position is sent, refreshed every 15 minutes while a weather widget is on the bar.")}</div>`;
  return h;
}
function wxResults() {
  if (S.found == null) return "";
  if (!S.found.length) return `<div class="empty">${T("Aucun résultat.", "No results.")}</div>`;
  return S.found.map((c, i) => `<button class="res" data-act="city" data-i="${i}"><span class="flag">${esc(c.cc || "")}</span><div><div class="t">${esc(c.name)}</div><div class="d">${esc([c.admin, c.country].filter(Boolean).join(", "))}</div></div></button>`).join("");
}

let TZ = null;
function pageClock(pg) {
  const c = S.p.clock;
  const d = new Date();
  const ex = (f) => {
    if (f === "long") return d.toLocaleDateString(LOC, { weekday: "long", day: "numeric", month: "long" });
    if (f === "num") return d.toLocaleDateString(LOC, { day: "2-digit", month: "2-digit", year: "numeric" });
    return d.toLocaleDateString(LOC, { weekday: "short", day: "numeric", month: "short" });
  };
  let h = hero(pg);
  h += `<div class="box">`;
  h += row(T("Format 24 heures", "24-hour time"), d.toLocaleTimeString(LOC, { hour: "2-digit", minute: "2-digit", hour12: !c.h24 }), sw("clock.h24", c.h24));
  h += row(T("Afficher les secondes", "Show seconds"), "", sw("clock.seconds", c.seconds));
  h += row(T("Date", "Date"), "", seg("clock.date", c.date, [["short", esc(ex("short"))], ["long", T("Longue", "Long")], ["num", esc(ex("num"))]]));
  h += `</div>`;
  if (!TZ) { try { TZ = Intl.supportedValuesOf("timeZone"); } catch { TZ = ["UTC", "Europe/Paris", "Europe/London", "America/New_York", "America/Los_Angeles", "Asia/Tokyo", "Asia/Dubai", "Africa/Casablanca", "Australia/Sydney"]; } }
  h += gh(T("Horloges du monde", "World clocks"), T("widget « Horloges du monde »", "“World clocks” widget"));
  h += `<div class="box">`;
  const wc = S.p.worldClocks || [];
  if (!wc.length) h += `<div class="empty">${T("Aucune horloge.", "No clocks.")}</div>`;
  wc.forEach((w, i) => {
    h += `<div class="wc"><input type="text" data-wc="${i}" data-f="name" value="${esc(w.name)}" placeholder="${T("Nom", "Name")}"><select data-wc="${i}" data-f="tz">${TZ.map((z) => `<option${z === w.tz ? " selected" : ""}>${esc(z)}</option>`).join("")}</select><button class="x" data-act="wcdel" data-i="${i}">${I.close}</button></div>`;
  });
  h += `</div>`;
  if (wc.length < 3) h += `<div style="margin-top:10px"><button class="btn" data-act="wcadd">${I.plus}${T("Ajouter une horloge", "Add a clock")}</button></div>`;
  return h;
}

function pagePins(pg) {
  let h = hero(pg);
  h += `<div class="box" data-sort="pins" data-axis="y">`;
  if (!S.pins.length) h += `<div class="empty">${T("Aucune appli épinglée.", "No pinned apps.")}</div>`;
  for (const p of S.pins) {
    const k = keyOf(p);
    h += `<div class="pin" data-sid="${esc(p)}"><span class="grip">${I.grip}</span>${pinFace(k)}<div class="tx"><b>${esc(pinName(k))}</b><span>${esc(p)}</span></div><button class="x" data-act="unpin" data-path="${esc(p)}" title="${T("Désépingler", "Unpin")}">${I.close}</button></div>`;
  }
  h += `</div>`;
  h += `<div class="note">${T("Glisse pour changer l'ordre. Pour épingler une appli : clic droit dessus dans la barre → « Épingler », ou fais-la glisser hors du groupe des fenêtres ouvertes. « Épingler à la barre des tâches » de Windows (menu Démarrer…) l'ajoute aussi, en direct.", "Drag to reorder. To pin an app: right-click it on the bar → “Pin”, or drag it out of the open windows group. Windows’ “Pin to taskbar” (Start menu…) adds it too, live.")}</div>`;
  h += gh(T("Windows", "Windows"));
  h += `<div class="box">` + row(T("Reprendre les épingles de Windows", "Import Windows pins"), T("Rajoute toutes les applis épinglées à la barre de Windows, même celles retirées d'ici.", "Adds back every app pinned to the Windows taskbar, even ones removed here."), `<button class="btn" data-act="reimport">${I.download}${T("Reprendre", "Import")}</button>`) + `</div>`;
  return h;
}

const RENDER = { layout: pageLayout, widgets: pageWidgets, look: pageLook, behavior: pageBehavior, weather: pageWeather, clock: pageClock, pins: pagePins };

/* ====================== rendu ====================== */

function renderNav() {
  $("#nav").innerHTML = PAGES.map((pg) => `<button class="nav${S.page === pg[0] ? " on" : ""}" data-go="${pg[0]}">${tileOf(pg[5], 24)}<span class="lbl">${T(pg[1], pg[2])}</span></button>`).join("");
}
let lastPage = "";
function render() {
  if (DR.on) return; // pas pendant un glisser
  const pg = PAGES.find((x) => x[0] === S.page) || PAGES[0];
  const main = $("#main");
  const st = main.scrollTop;
  const focus = document.activeElement && document.activeElement.id;
  const caret = focus && document.activeElement.selectionStart;
  main.innerHTML = `<div class="page"${lastPage === S.page ? ' style="animation:none"' : ""}>${RENDER[pg[0]](pg)}</div>`;
  if (lastPage === S.page) main.scrollTop = st;
  else main.scrollTop = 0;
  lastPage = S.page;
  if (focus && $("#" + focus)) { const f = $("#" + focus); f.focus(); try { f.setSelectionRange(caret, caret); } catch {} }
  if (S.page === "weather") { const q = $("#wq"); if (q && S.q != null && q.value !== S.q) q.value = S.q; }
}
function go(page) {
  if (!RENDER[page]) page = "layout";
  S.page = page;
  renderNav();
  render();
  if (page === "weather") loadWx();
}

/* ====================== interactions ====================== */

document.addEventListener("click", (e) => {
  if (DR.justDropped) return;
  const nav = e.target.closest("[data-go]");
  if (nav) { go(nav.dataset.go); return; }
  const pick = e.target.closest("[data-pick]");
  if (pick) { S.sel = S.sel === pick.dataset.pick ? null : pick.dataset.pick; render(); return; }
  const setb = e.target.closest("button[data-set]");
  if (setb) {
    setPath(S.p, setb.dataset.set, parseVal(setb.dataset.val));
    save();
    render();
    return;
  }
  const ob = e.target.closest("button[data-opt]");
  if (ob) { opt(ob.dataset.opt, ob.dataset.val); render(); return; }
  const a = e.target.closest("[data-act]");
  if (!a) return;
  const list = () => barFinal(S.p.items, S.pins);
  switch (a.dataset.act) {
    case "add": {
      const r = barAdd(list(), a.dataset.kind, S.sel);
      S.p.items = r.items;
      S.sel = r.id;
      save();
      render();
      break;
    }
    case "move": {
      const l = list(), i = l.indexOf(S.sel), j = i + Number(a.dataset.dir);
      if (i < 0 || j < 0 || j >= l.length) break;
      [l[i], l[j]] = [l[j], l[i]];
      S.p.items = l;
      save();
      render();
      break;
    }
    case "remove": {
      const id = S.sel;
      if (!id) break;
      S.sel = null;
      if (id.startsWith("pin:")) { const p = S.pins.find((x) => keyOf(x) === id.slice(4)); if (p) unpin(p); }
      S.p.items = list().filter((x) => x !== id);
      save();
      render();
      break;
    }
    case "editbar": emit("bar-edit", true); break;
    case "resetLayout": S.p.items = BAR_DEFAULTS.items.slice(); S.p.center = true; S.sel = null; save(); render(); break;
    case "resetLook": {
      for (const k of ["style", "shape", "tint", "blur", "refraction", "rim", "radius", "shadow", "caps", "accent", "logo", "indicator", "icon"]) S.p[k] = BAR_DEFAULTS[k];
      save();
      opt("size", "l");
      render();
      break;
    }
    case "city": {
      const c = S.found && S.found[+a.dataset.i];
      if (!c) break;
      S.p.weather = { ...S.p.weather, name: c.name, lat: c.lat, lon: c.lon };
      S.found = null;
      S.q = "";
      S.wx = null;
      // le widget météo apparaît s'il n'est pas déjà sur la barre
      if (!list().includes("weather")) S.p.items = barAdd(list(), "weather").items;
      save();
      render();
      loadWx();
      break;
    }
    case "wcadd": S.p.worldClocks = [...(S.p.worldClocks || []), { name: "Londres", tz: "Europe/London" }].slice(0, 3); save(); render(); break;
    case "wcdel": S.p.worldClocks = (S.p.worldClocks || []).filter((_, i) => i !== +a.dataset.i); save(); render(); break;
    case "unpin": unpin(a.dataset.path); break;
    case "reimport": invoke("bar_pins_reimport").then((p) => { if (Array.isArray(p)) { S.pins = p; render(); } }).catch(() => {}); break;
  }
});
function unpin(path) {
  invoke("bar_pin", { path, pin: false, before: null }).then((p) => {
    if (Array.isArray(p)) S.pins = p;
    S.p.items = S.p.items.filter((i) => i !== "pin:" + keyOf(path));
    save();
    render();
  }).catch(() => {});
}

document.addEventListener("input", (e) => {
  const t = e.target;
  if (t.matches('input[type="range"][data-set]')) {
    const v = +t.value;
    setPath(S.p, t.dataset.set, v);
    t.style.setProperty("--p", ((v - t.min) / (t.max - t.min)) * 100 + "%");
    t.nextElementSibling.textContent = v + t.dataset.unit;
    save();
  } else if (t.matches('input[type="color"][data-set]')) {
    setPath(S.p, t.dataset.set, t.value);
    save();
  } else if (t.id === "wq") {
    S.q = t.value;
    clearTimeout(S.qT);
    const q = t.value.trim();
    if (q.length < 2) { S.found = null; $("#wres").innerHTML = ""; return; }
    S.qT = setTimeout(() => {
      invoke("weather_search", { q }).then((r) => {
        if (S.q.trim() !== q) return;
        S.found = Array.isArray(r) ? r : [];
        const box = $("#wres");
        if (box) box.innerHTML = wxResults();
      }).catch(() => {});
    }, 300);
  } else if (t.dataset.wc != null && t.dataset.f === "name") {
    S.p.worldClocks[+t.dataset.wc].name = t.value;
    save();
  }
});
document.addEventListener("change", (e) => {
  const t = e.target;
  if (t.matches('input[type="checkbox"][data-set]')) { setPath(S.p, t.dataset.set, t.checked); save(); render(); }
  else if (t.matches('input[type="checkbox"][data-opt]')) opt(t.dataset.opt, t.checked);
  else if (t.matches('input[type="checkbox"][data-widget]')) {
    const id = t.dataset.widget;
    const l = barFinal(S.p.items, S.pins);
    S.p.items = t.checked ? barAdd(l, id).items : l.filter((x) => x !== id);
    save();
    render();
  } else if (t.matches('input[type="color"][data-set]')) render();
  else if (t.matches("select[data-wc]")) { S.p.worldClocks[+t.dataset.wc].tz = t.value; save(); }
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Enter" && e.target.id === "wq" && S.found && S.found[0]) { const b = document.querySelector('[data-act="city"]'); if (b) b.click(); }
  if ((e.key === "Delete" || e.key === "Backspace") && S.page === "layout" && S.sel && !e.target.closest("input")) { const b = document.querySelector('[data-act="remove"]'); if (b) b.click(); }
  if ((e.key === "ArrowLeft" || e.key === "ArrowRight") && S.page === "layout" && S.sel && !e.target.closest("input")) { const b = document.querySelector(`[data-act="move"][data-dir="${e.key === "ArrowLeft" ? -1 : 1}"]`); if (b) b.click(); }
});

/* glisser pour réordonner (miniature de la barre, épingles) */
const DR = { el: null, on: false, justDropped: false };
document.addEventListener("pointerdown", (e) => {
  if (e.button !== 0) return;
  const el = e.target.closest("[data-sort] > [data-sid]");
  if (!el || e.target.closest("[data-act], input, select")) return;
  const box = el.parentElement, ax = box.dataset.axis || "x";
  const r = el.getBoundingClientRect();
  Object.assign(DR, { el, box, ax, id: e.pointerId, x0: e.clientX, y0: e.clientY, on: false, grab: ax === "x" ? e.clientX - r.left : e.clientY - r.top });
});
addEventListener("pointermove", (e) => {
  if (!DR.el || e.pointerId !== DR.id) return;
  const { el, box, ax } = DR;
  if (!DR.on) {
    if (Math.abs(e.clientX - DR.x0) < 4 && Math.abs(e.clientY - DR.y0) < 4) return;
    DR.on = true;
    try { el.setPointerCapture(DR.id); } catch {}
    el.classList.add("dragging");
  }
  el.style.transform = "";
  const pos = (ax === "x" ? e.clientX : e.clientY) - DR.grab;
  const size = ax === "x" ? el.offsetWidth : el.offsetHeight;
  const mid = pos + size / 2;
  const sibs = [...box.children].filter((c) => c !== el && c.dataset.sid);
  const before = sibs.find((c) => { const r = c.getBoundingClientRect(); return (ax === "x" ? r.left + r.width / 2 : r.top + r.height / 2) > mid; }) || null;
  if (before !== el.nextElementSibling) box.insertBefore(el, before);
  const r = el.getBoundingClientRect();
  el.style.transform = ax === "x" ? `translateX(${pos - r.left}px)` : `translateY(${pos - r.top}px)`;
});
function dropSort() {
  if (!DR.el) return;
  const { el, box, on } = DR;
  DR.el = null;
  if (!on) return;
  el.classList.remove("dragging");
  el.style.transform = "";
  DR.justDropped = true;
  setTimeout(() => (DR.justDropped = false), 0);
  const ids = [...box.children].map((c) => c.dataset.sid).filter(Boolean);
  if (box.dataset.sort === "items") {
    S.p.items = ids;
    S.sel = el.dataset.sid;
    save();
    render();
  } else if (box.dataset.sort === "pins") {
    invoke("bar_set_pins", { pins: ids }).then((p) => { if (Array.isArray(p)) S.pins = p; render(); }).catch(() => {});
  }
}
addEventListener("pointerup", dropSort);
addEventListener("pointercancel", dropSort);

/* ====================== données ====================== */

async function loadWx() {
  const w = S.p.weather;
  if (w.lat == null) return;
  try { S.wx = await invoke("weather_get", { lat: w.lat, lon: w.lon, unit: w.unit }); } catch { S.wx = null; }
  if (S.page === "weather") render();
}
function applyAll(r) {
  if (!r) return;
  if (r.prefs !== undefined && Date.now() - dirtyAt > 1200) S.p = barMerge(r.prefs);
  if (r.size) S.size = r.size;
  if (r.autohide != null) S.autohide = !!r.autohide;
  if (r.hide_native != null) S.hide_native = !!r.hide_native;
  if (Array.isArray(r.pins)) S.pins = r.pins;
}

listen("bar-prefs", (e) => {
  if (Date.now() - dirtyAt < 1200 || DR.on) return;
  S.p = barMerge(e.payload);
  if (!document.activeElement || !document.activeElement.matches("input")) render();
});
listen("bar-prefs-opts", (e) => { applyAll({ ...e.payload, prefs: undefined }); render(); });
listen("bar-config", (e) => {
  const c = e.payload || {};
  if (Array.isArray(c.pins)) S.pins = c.pins;
  if (c.size) S.size = c.size;
  if (c.autohide != null) S.autohide = !!c.autohide;
  if (c.hide_native != null) S.hide_native = !!c.hide_native;
  if (!DR.on && !(document.activeElement && document.activeElement.matches("input"))) render();
});
listen("barset-section", (e) => { if (e.payload) go(String(e.payload)); });

async function boot() {
  document.title = T("Paramètres de la barre", "Taskbar settings");
  $("#brand-t").textContent = T("Barre des tâches", "Taskbar");
  $("#foot").textContent = T("Clic droit sur la barre → « Paramètres de la barre » pour revenir ici.", "Right-click the bar → “Taskbar settings” to come back here.");
  try { applyAll(await invoke("bar_prefs_get")); } catch {}
  const h = location.hash.slice(1);
  go(h || "layout");
  // le fond d'écran pour les miniatures (facultatif)
  invoke("bar_state").then((st) => { if (st && st.wall) { S.wall = st.wall; render(); } }).catch(() => {});
}
boot();

/* ====================== démo dans un navigateur ====================== */

function demoIcon(color, letter) {
  return "data:image/svg+xml," + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="4" y="4" width="56" height="56" rx="15" fill="${color}"/><text x="32" y="43" font-family="Segoe UI" font-size="28" font-weight="700" fill="#fff" text-anchor="middle">${letter}</text></svg>`);
}
function demoInvoke(cmd, a) {
  const pins = ["C:\\pins\\Explorateur de fichiers.lnk", "C:\\pins\\Google Chrome.lnk", "C:\\pins\\Spotify.lnk", "C:\\pins\\Steam.lnk"];
  switch (cmd) {
    case "bar_prefs_get": return Promise.resolve({ prefs: { weather: { name: "Paris", lat: 48.85, lon: 2.35, unit: "c" } }, size: "l", autohide: false, hide_native: true, pins, enabled: true });
    case "bar_icon": {
      const n = (a.exe || "").split("\\").pop().replace(".lnk", "");
      const col = { "Explorateur de fichiers": "#f2b400", "Google Chrome": "#4285f4", Spotify: "#1db954", Steam: "#1b2838" }[n] || "#666";
      return Promise.resolve({ icon: demoIcon(col, n[0]), name: n });
    }
    case "weather_search": return Promise.resolve([{ name: "Lyon", admin: "Auvergne-Rhône-Alpes", country: "France", cc: "FR", lat: 45.75, lon: 4.85 }, { name: "Lyons", admin: "Colorado", country: "États-Unis", cc: "US", lat: 40.2, lon: -105.3 }]);
    case "weather_get": return Promise.resolve({ current: { temperature_2m: 11.4, weather_code: 2, is_day: 1 } });
    case "bar_set_pins": return Promise.resolve(a.pins);
    case "bar_pin": return Promise.resolve(pins.filter((p) => p !== a.path));
    default: return Promise.resolve(null);
  }
}
