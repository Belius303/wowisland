/* WowIsland — labo de la vraie barre : ses réglages (les mêmes que dans l'appli), ses widgets,
   des panneaux qu'on réduit, et la barre qu'on promène sur le fond pour voir le verre liquide. */
(() => {
  "use strict";
  const WI = window.WI, { $, $$, t } = WI;
  const lab = $("#lab"), wrap = $("#labWrap");
  if (!lab) return;
  const scale = WI.fitStage(wrap);
  const SW = 1360, SH = 760;

  const WALLS = [
    { src: "assets/img/wall-waves.webp", fr: "Vagues", en: "Waves" },
    { src: "assets/img/wall-flower.webp", fr: "Lotus", en: "Lotus" },
    { src: "assets/img/wall-lake.webp", fr: "Lac", en: "Lake" },
  ];
  let wall = WALLS[0].src;

  // quelques applis ouvertes, pour voir les indicateurs sous les icônes
  const RUN = [
    { id: 1, k: "spotify", title: "Spotify Premium", min: true },
    { id: 2, k: "zen", title: "YouTube — Zen Browser" },
    { id: 3, k: "discord", title: "#général — Discord" },
    { id: 4, k: "vscode", title: "site.js — wowisland — Visual Studio Code" },
  ];
  let runActive = 2;
  const bar = new WI.BarFrame($("#labBar"), "lab", {
    w: SW, h: SH, wall, paintWall: true,
    windows: () => RUN.map((r) => ({ id: r.id, title: r.title, exe: WI.APPS[r.k].path, active: r.id === runActive, min: !!r.min && r.id !== runActive })),
    activate(id) { runActive = runActive === id ? 0 : id; bar.syncWindows(); },
    launch() {},
    onPrefs() { renderPanel(); renderShelf(); placeGrip(); },
    onSettings() { unmin("cust"); flash($("#cust")); },
    onReady() { if (off.x || off.y) api().move(off.x, off.y); renderPanel(); renderShelf(); placeGrip(); },
  });
  const api = () => bar.api();
  const prefs = () => (api() ? api().prefs() : JSON.parse(JSON.stringify(WI.BAR_PREFS)));
  function set(patch) {
    const a = api();
    if (!a) return;
    a.apply({ ...a.prefs(), ...patch });
    renderPanel();
    requestAnimationFrame(placeGrip);
  }
  const flash = (el) => { el.classList.remove("flash"); void el.offsetWidth; el.classList.add("flash"); };

  /* ------------------------------------------------------- personnaliser */
  const MATS = [["liquid", "Verre liquide", "Liquid glass"], ["clear", "Transparent", "Clear"], ["frost", "Verre dépoli", "Frosted glass"], ["dark", "Sombre", "Dark"], ["light", "Clair", "Light"]];
  const SHAPES = [["full", "Pleine largeur", "Full width"], ["float", "Flottante", "Floating"], ["pill", "Îlot central", "Centered island"]];
  const ACCENTS = ["#ff375f", "#ff453a", "#ff9f0a", "#ffd60a", "#30d158", "#64d2ff", "#0a84ff", "#5e5ce6", "#bf5af2", "#ffffff"];
  const LOGOS = [["white", "Blanc", "White"], ["blood", "Sang", "Blood"], ["blue", "Bleu", "Blue"], ["accent", "Accent", "Accent"]];
  const SLIDERS = {
    tint: ["Teinte", "Tint", 0, 60, 1, "%"],
    blur: ["Flou", "Blur", 0, 20, 1, "px"],
    refraction: ["Réfraction des bords", "Edge refraction", 0, 100, 1, "%"],
    rim: ["Reflets du contour", "Rim highlights", 0, 100, 1, "%"],
    radius: ["Arrondi", "Corner radius", 0, 36, 1, "px"],
    icon: ["Taille des icônes", "Icon size", 70, 150, 5, "%"],
  };
  const slider = (k, p) => {
    const [fr, en, min, max, step, unit] = SLIDERS[k];
    const v = +p[k];
    const off = k === "refraction" && !["liquid", "light"].includes(p.style);
    return `<label class="cs-sl${off ? " off" : ""}"><span>${t(fr, en)}</span><em>${v} ${unit}</em><input type="range" data-k="${k}" min="${min}" max="${max}" step="${step}" value="${v}" style="--v:${((v - min) / (max - min)) * 100}%"${off ? " disabled" : ""}></label>`;
  };
  const sw = (k, on, fr, en) => `<label class="cs-sw"><span>${t(fr, en)}</span><input type="checkbox" data-k="${k}"${on ? " checked" : ""}><i></i></label>`;
  function renderPanel() {
    const p = prefs();
    const wallCss = `url(${wall})`;
    lab.style.setProperty("--acc", String(p.accent).toLowerCase() === "#ffffff" ? "#c8c8d2" : p.accent);
    $("#custBody").innerHTML = `
      <p class="cap">${t("MATIÈRE", "MATERIAL")}</p>
      <div class="mats">${MATS.map(([k, fr, en]) => `<button class="mat${p.style === k ? " on" : ""}" data-style="${k}"><span class="mat-v" style="background-image:${wallCss}"><i class="mb-${k}"><b></b><b></b><b></b></i></span><span>${t(fr, en)}</span></button>`).join("")}</div>
      <div class="two">${slider("tint", p)}${slider("blur", p)}</div>
      <div class="two">${slider("refraction", p)}${slider("rim", p)}</div>
      <div class="two">${sw("shadow", p.shadow, "Ombre portée", "Drop shadow")}${sw("caps", p.caps, "Capsules", "Capsules")}</div>
      <p class="cap">${t("FORME", "SHAPE")}</p>
      <div class="seg">${SHAPES.map(([k, fr, en]) => `<button data-shape="${k}" class="${p.shape === k ? "on" : ""}">${t(fr, en)}</button>`).join("")}</div>
      <div class="two">${slider("radius", p)}${slider("icon", p)}</div>
      <p class="cap">${t("COULEUR D’ACCENT", "ACCENT COLOR")}</p>
      <div class="sws">${ACCENTS.map((c) => `<button data-accent="${c}" class="${String(p.accent).toLowerCase() === c ? "on" : ""}" style="--c:${c}" aria-label="${c}"></button>`).join("")}</div>
      <p class="cap">${t("BOUTON DÉMARRER", "START BUTTON")}</p>
      <div class="seg logos">${LOGOS.map(([k, fr, en]) => `<button data-logo="${k}" class="${p.logo === k ? "on" : ""}"><svg class="i lg-${k}" viewBox="0 0 24 24"><rect x="3" y="3" width="8" height="8" rx="1.6"/><rect x="13" y="3" width="8" height="8" rx="1.6"/><rect x="3" y="13" width="8" height="8" rx="1.6"/><rect x="13" y="13" width="8" height="8" rx="1.6"/></svg>${t(fr, en)}</button>`).join("")}</div>
      <p class="cap">${t("FOND D’ÉCRAN DE LA DÉMO", "DEMO WALLPAPER")}</p>
      <div class="walls">${WALLS.map((w) => `<button data-wall="${w.src}" class="${w.src === wall ? "on" : ""}" style="background-image:url(${w.src})" aria-label="${t(w.fr, w.en)}"></button>`).join("")}</div>`;
  }
  const body = $("#custBody");
  body.addEventListener("input", (e) => {
    const el = e.target;
    if (el.type !== "range") return;
    const [, , min, max, , unit] = SLIDERS[el.dataset.k];
    el.style.setProperty("--v", ((el.value - min) / (max - min)) * 100 + "%");
    el.previousElementSibling.textContent = el.value + " " + unit;
    const a = api();
    if (a) a.apply({ ...a.prefs(), [el.dataset.k]: +el.value });
    if (el.dataset.k === "radius" || el.dataset.k === "icon") requestAnimationFrame(placeGrip);
  });
  body.addEventListener("change", (e) => { if (e.target.type === "checkbox") set({ [e.target.dataset.k]: e.target.checked }); });
  body.addEventListener("click", (e) => {
    const b = e.target.closest("button");
    if (!b) return;
    if (b.dataset.style) set({ style: b.dataset.style });
    else if (b.dataset.shape) { set({ shape: b.dataset.shape }); clampBar(); }
    else if (b.dataset.accent) set({ accent: b.dataset.accent });
    else if (b.dataset.logo) set({ logo: b.dataset.logo });
    else if (b.dataset.wall) { wall = b.dataset.wall; bar.setWall(wall); renderPanel(); }
  });
  $("#labReset").addEventListener("click", () => {
    wall = WALLS[0].src;
    bar.setWall(wall);
    moveTo(0, 0);
    const a = api();
    if (a) { a.edit(false); a.apply(JSON.parse(JSON.stringify(WI.BAR_PREFS))); }
    renderPanel(); renderShelf();
    requestAnimationFrame(placeGrip);
  });

  /* ------------------------------------------------------------ widgets */
  const SHELF = [
    ["media", "i-music", "Musique", "Music"], ["weather", "i-cloud-sun", "Météo", "Weather"], ["temp", "i-thermo", "Température", "Temperature"],
    ["claude", "i-asterisk", "Claude", "Claude"], ["phone", "i-phone", "iPhone", "iPhone"], ["net", "i-activity", "Réseau", "Network"],
    ["world", "i-globe", "Horloges", "World clocks"], ["progress", "i-hourglass", "Progression", "Progress"], ["sysgraph", "i-cpu", "Activité", "Activity"],
  ];
  function renderShelf() {
    const a = api();
    $("#shelfGrid").innerHTML = SHELF.map(([k, ic, fr, en]) => `<button class="wt${a && a.has(k) ? " in" : ""}" data-wid="${k}"><svg class="i"><use href="#${ic}"/></svg><span>${t(fr, en)}</span></button>`).join("")
      + `<button class="wt wt-edit" data-edit><svg class="i"><use href="#i-edit"/></svg><span>${t("Réorganiser", "Rearrange")}</span></button>`;
  }
  $("#shelfGrid").addEventListener("click", (e) => {
    const b = e.target.closest("button");
    const a = api();
    if (!b || !a) return;
    if (b.dataset.edit !== undefined) { a.edit(!a.editing()); return; }
    const k = b.dataset.wid;
    if (a.has(k)) a.remove(k); else a.add(k);
    renderShelf();
    requestAnimationFrame(placeGrip);
  });

  /* ------------------------------------------------- panneaux réductibles */
  function min(id) { $("#" + id).classList.add("min"); $(`[data-unmin="${id}"]`).hidden = false; }
  function unmin(id) { $("#" + id).classList.remove("min"); $(`[data-unmin="${id}"]`).hidden = true; }
  for (const b of $$("[data-min]", lab)) b.addEventListener("click", () => min(b.dataset.min));
  for (const b of $$("[data-unmin]", lab)) b.addEventListener("click", () => unmin(b.dataset.unmin));

  /* ----------------------------------------------- promener la barre */
  const off = { x: 0, y: 0 };
  const grip = $("#labGrip");
  function baseRect() { const a = api(); if (!a) return null; const r = a.rect(); return { left: r.left - off.x, right: r.right - off.x, top: r.top - off.y, bottom: r.bottom - off.y, width: r.width }; }
  function moveTo(x, y) {
    const r = baseRect();
    if (!r) return;
    off.x = Math.round(Math.max(8 - r.left, Math.min(SW - 8 - r.right, x)));
    off.y = Math.round(Math.max(56 - r.top, Math.min(0, y)));
    api().move(off.x, off.y);
    $("#labCenter").hidden = !off.x && !off.y;
    placeGrip();
  }
  const clampBar = () => requestAnimationFrame(() => moveTo(off.x, off.y));
  function placeGrip() {
    const a = api();
    if (!a) return;
    const r = a.rect();
    grip.style.left = r.left + r.width / 2 + "px";
    grip.style.top = r.top - 14 + "px";
    grip.hidden = a.editing();
  }
  grip.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    const s = scale(), x0 = e.clientX, y0 = e.clientY, sx = off.x, sy = off.y;
    grip.setPointerCapture(e.pointerId);
    grip.classList.add("on");
    lab.classList.add("moving");
    const mv = (ev) => moveTo(sx + (ev.clientX - x0) / s, sy + (ev.clientY - y0) / s);
    const up = () => { grip.classList.remove("on"); lab.classList.remove("moving"); grip.removeEventListener("pointermove", mv); grip.removeEventListener("pointerup", up); grip.removeEventListener("pointercancel", up); };
    grip.addEventListener("pointermove", mv);
    grip.addEventListener("pointerup", up);
    grip.addEventListener("pointercancel", up);
  });
  $("#labCenter").addEventListener("click", () => moveTo(0, 0));
  // la barre change de taille toute seule (horloge, widgets ajoutés à la main…) : la poignée suit
  setInterval(() => { if (bar.win) placeGrip(); }, 800);

  WI.on("lang", () => { renderShelf(); renderPanel(); });
  WI.lazy(lab, () => bar.mount());
})();
