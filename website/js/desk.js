/* WowIsland — démo bureau : de fausses fenêtres Windows, la vraie île et la vraie barre.
   Chaque appli déclenche ce qui arrive vraiment sur un PC : musique, lien copié, code par mail, vocal, partie de LoL. */
(() => {
  "use strict";
  const WI = window.WI, { $, $$, t } = WI;
  const desk = $("#desk"), wrap = $("#deskWrap");
  if (!desk) return;
  const P = WI.player;
  const scale = WI.fitStage(wrap);
  const abs = (u) => new URL(u, location.href).href;
  const fmt = (s) => { s = Math.max(0, Math.floor(s)); const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), x = String(s % 60).padStart(2, "0"); return h ? `${h}:${String(m).padStart(2, "0")}:${x}` : `${m}:${x}`; };
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  let visible = false;
  new IntersectionObserver(([e]) => (visible = e.isIntersecting)).observe(desk);

  /* ---------------------------------------------------------------- l'île */
  const isl = new WI.Island($("#deskIsland"), "desk");
  WI.clipIsland(isl);
  WI.hideTopWhile(desk);

  /* -------------------------------------------------------------- missions */
  const done = new Set();
  function mission(m) {
    if (done.has(m)) return;
    done.add(m);
    const li = $(`#sticky li[data-m="${m}"]`);
    if (li) li.classList.add("done");
    if (done.size >= $$("#sticky li").length) $("#sticky .sticky-done").hidden = false;
  }
  for (const li of $$("#sticky li[data-go]")) li.addEventListener("click", () => openWin(li.dataset.go));
  WI.on("islandTouched", (i) => { if (i === isl) mission("hover"); });

  /* ----------------------------------------------------------------- toast */
  let toastT = 0;
  function toast(html, ms = 2600) {
    const el = $("#deskToast");
    el.innerHTML = html;
    el.classList.add("show");
    clearTimeout(toastT);
    toastT = setTimeout(() => el.classList.remove("show"), ms);
  }

  /* -------------------------------------------------------------- fenêtres */
  const WINS = {};
  let zTop = 20, seq = 100, active = null, dragging = false;
  for (const el of $$(".win", desk)) WINS[el.dataset.app] = { k: el.dataset.app, el, id: ++seq, open: false, min: false, max: false };
  const byId = (id) => Object.values(WINS).find((w) => w.id === id);
  const titleOf = (w) => {
    if (w.k === "youtube") return YT.cur ? `${t(YT.cur.fr, YT.cur.en)} - YouTube — Zen Browser` : "YouTube — Zen Browser";
    if (w.k === "gmail") return t("Boîte de réception — Gmail — Zen Browser", "Inbox — Gmail — Zen Browser");
    if (w.k === "notepad") return t("week-end.txt - Bloc-notes", "weekend.txt - Notepad");
    if (w.k === "trash") return t("Corbeille", "Recycle Bin");
    if (w.k === "steam") return t("Connexion à Steam", "Sign in to Steam");
    if (w.k === "spotify") return P.playing ? `${P.track.title} • Josh Woodward` : "Spotify Premium";
    return w.el.dataset.title || w.k;
  };
  const barWindows = () => Object.values(WINS).filter((w) => w.open).map((w) => ({
    id: w.id, title: titleOf(w), exe: WI.APPS[w.el.dataset.exe].path, active: w === active && !w.min, min: w.min,
  }));
  const sync = () => bar.syncWindows();

  function focusWin(w) {
    if (!w) { active = null; for (const x of Object.values(WINS)) x.el.classList.remove("active"); sync(); return; }
    w.el.style.zIndex = ++zTop;
    active = w;
    for (const x of Object.values(WINS)) x.el.classList.toggle("active", x === w);
    sync();
  }
  function topmost() {
    return Object.values(WINS).filter((w) => w.open && !w.min).sort((a, b) => (+b.el.style.zIndex || 0) - (+a.el.style.zIndex || 0))[0] || null;
  }
  function openWin(k) {
    const w = WINS[k];
    if (!w) return;
    if (!w.open) {
      w.open = true;
      w.el.hidden = false;
      w.el.classList.remove("closing", "minimized");
      w.el.classList.add("opening");
      requestAnimationFrame(() => requestAnimationFrame(() => w.el.classList.remove("opening")));
      if (OPEN[k]) OPEN[k]();
    }
    if (w.min) { w.min = false; w.el.classList.remove("minimized"); }
    focusWin(w);
  }
  function minimize(w) {
    w.min = true;
    w.el.classList.add("minimized");
    if (active === w) focusWin(topmost());
    else sync();
  }
  function closeWin(w) {
    if (!w.open) return;
    w.open = false; w.min = false;
    w.el.classList.add("closing");
    setTimeout(() => { if (!w.open) { w.el.hidden = true; w.el.classList.remove("closing", "maxed"); w.max = false; } }, 220);
    if (CLOSE[w.k]) CLOSE[w.k]();
    if (active === w) focusWin(topmost());
    else sync();
  }
  function toggleMax(w) { w.max = !w.max; w.el.classList.toggle("maxed", w.max); focusWin(w); }

  for (const w of Object.values(WINS)) {
    const el = w.el;
    el.addEventListener("pointerdown", () => { if (active !== w) focusWin(w); }, true);
    for (const b of $$("[data-w]", el)) b.addEventListener("click", (e) => {
      e.stopPropagation();
      const a = b.dataset.w;
      if (a === "min") minimize(w); else if (a === "max") toggleMax(w); else closeWin(w);
    });
    const tb = $(".tbar", el);
    tb.addEventListener("dblclick", (e) => { if (!e.target.closest("[data-w]") && $('[data-w="max"]', el)) toggleMax(w); });
    tb.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || e.target.closest("[data-w]") || w.max) return;
      e.preventDefault();
      const s = scale();
      const x0 = e.clientX, y0 = e.clientY;
      const cs = getComputedStyle(el);
      const L = parseFloat(cs.getPropertyValue("--x")), T = parseFloat(cs.getPropertyValue("--y"));
      const ww = el.offsetWidth;
      dragging = true;
      el.classList.add("dragging");
      tb.setPointerCapture(e.pointerId);
      const move = (ev) => {
        const x = Math.max(80 - ww, Math.min(1280 - 80, L + (ev.clientX - x0) / s));
        const y = Math.max(0, Math.min(800 - 64 - 40, T + (ev.clientY - y0) / s));
        el.style.setProperty("--x", x + "px");
        el.style.setProperty("--y", y + "px");
      };
      const up = () => { dragging = false; el.classList.remove("dragging"); tb.removeEventListener("pointermove", move); tb.removeEventListener("pointerup", up); tb.removeEventListener("pointercancel", up); };
      tb.addEventListener("pointermove", move);
      tb.addEventListener("pointerup", up);
      tb.addEventListener("pointercancel", up);
    });
  }
  for (const b of $$(".dicon", desk)) {
    b.addEventListener("click", () => { $$(".dicon", desk).forEach((x) => x.classList.toggle("sel", x === b)); openWin(b.dataset.open); });
  }
  desk.addEventListener("pointerdown", (e) => {
    if (!e.target.closest(".dicon")) $$(".dicon", desk).forEach((x) => x.classList.remove("sel"));
    if (e.target === desk || e.target.classList.contains("desk-wall")) focusWin(null);
    bar.emit("bar-outside", null);
  });

  /* ------------------------------------------------------------ la barre */
  const LAUNCH = { spotify: "spotify", zen: "youtube", discord: "discord", steam: "steam", league: "league", notepad: "notepad" };
  const bar = new WI.BarFrame($("#deskBar"), "desk", {
    w: 1280, h: 800, wall: "assets/img/wall-flower.webp", passthrough: true,
    windows: barWindows,
    launch(k) {
      if (LAUNCH[k]) return openWin(LAUNCH[k]);
      const app = WI.APPS[k];
      toast(t(`<b>${app ? app.name : "Cette appli"}</b> n’est pas dans cette démo. Essaie Spotify, Zen, Discord, Steam ou League.`, `<b>${app ? app.en || app.name : "This app"}</b> isn’t part of this demo. Try Spotify, Zen, Discord, Steam or League.`));
    },
    activate(id) { const w = byId(id); if (!w) return; if (w === active && !w.min) minimize(w); else openWin(w.k); },
    close(id) { const w = byId(id); if (w) closeWin(w); },
    onSettings() { $("#bar").scrollIntoView({ behavior: "smooth" }); },
  });
  desk.addEventListener("pointermove", (e) => {
    if (dragging || e.buttons) return;
    const p = WI.local(desk, scale, e);
    bar.probe(p.x, p.y);
  }, { passive: true });

  /* =============================================================== Spotify */
  const spTracks = $("#spTracks");
  spTracks.innerHTML = P.tracks.map((tr, i) => `<li data-i="${i}"><span class="n">${i + 1}</span><span class="eq"><i></i><i></i><i></i></span><img src="${tr.cover}" alt=""><div><b>${tr.title}</b><span>Josh Woodward</span></div><em>${tr.album}</em><time>${fmt(tr.dur)}</time></li>`).join("");
  spTracks.addEventListener("click", (e) => { const li = e.target.closest("li"); if (!li) return; P.play(+li.dataset.i); mission("music"); });
  const spWin = WINS.spotify.el;
  for (const b of $$("[data-sp]", spWin)) b.addEventListener("click", () => {
    const a = b.dataset.sp;
    if (a === "toggle") { if (P.playing && !P.sound) P.setSound(true); else P.toggle(); if (P.playing) mission("music"); }
    else if (a === "next") { P.next(); if (!P.sound) P.setSound(true); mission("music"); }
    else if (a === "prev") { P.prev(); if (!P.sound) P.setSound(true); mission("music"); }
    else b.classList.toggle("on");
  });
  $("#spBar").addEventListener("pointerdown", (e) => {
    const r = e.currentTarget.getBoundingClientRect();
    P.seek(((e.clientX - r.left) / r.width) * P.track.dur);
    if (!P.sound) P.setSound(true);
  });
  $("#spVol").addEventListener("input", (e) => WI.setVolume(+e.target.value, "spotify"));
  WI.on("volume", ({ v, from }) => { if (from !== "spotify") $("#spVol").value = v; }); // réglé depuis l'île
  $(".sp-mute", spWin).addEventListener("click", () => mission("music"));
  let lastIdx = -1;
  function spRender() {
    const tr = P.track;
    spWin.classList.toggle("playing", P.playing);
    spWin.classList.toggle("muted", !P.sound);
    if (lastIdx !== P.idx) {
      lastIdx = P.idx;
      $("#spArt").src = tr.cover;
      $("#spTitle").textContent = tr.title;
      $("#spDur").textContent = fmt(tr.dur);
      $$("li", spTracks).forEach((li, i) => li.classList.toggle("cur", i === P.idx));
      if (WINS.spotify.open) sync();
    }
  }
  WI.on("player", spRender);
  WI.on("sound", spRender);
  (function tick() {
    if (WINS.spotify.open && !WINS.spotify.min && visible) {
      const pos = P.position();
      $("#spPos").textContent = fmt(pos);
      $("#spBar i").style.width = (pos / P.track.dur) * 100 + "%";
    }
    requestAnimationFrame(tick);
  })();

  /* =============================================================== YouTube */
  const VIDS = [
    { id: "7Kd2fQmXb4E", fr: "Descente en VTT au lever du soleil, 4K", en: "Sunrise mountain bike descent, 4K", ch: "TrailMind", subs: "182 k", likes: "12 k", dur: 292, thumb: "assets/img/thumb-bike.webp", av: "linear-gradient(135deg,#f5a524,#6b3d12)", top: 2160 },
    { id: "Lf9rN2eQpT0", fr: "Lofi sur les toits, pluie et néons", en: "Rooftop lofi, rain and neon", ch: "NightDesk", subs: "1,4 M", likes: "48 k", dur: 3734, thumb: "assets/img/thumb-lofi.webp", av: "linear-gradient(135deg,#7b4dff,#ff3d7f)", top: 1080 },
    { id: "Rm20xC7uYhk", fr: "Le ramen parfait en 20 minutes", en: "The perfect ramen in 20 minutes", ch: "Cuisine Libre", subs: "640 k", likes: "21 k", dur: 728, thumb: "assets/img/thumb-ramen.webp", av: "linear-gradient(135deg,#ff7a59,#c81e14)", top: 2160 },
    { id: "Cn4tLv8wQa2", fr: "Concert en plein air, la foule en délire", en: "Open-air concert, the crowd goes wild", ch: "Live Arena", subs: "2,1 M", likes: "96 k", dur: 401, thumb: "assets/img/thumb-concert.webp", av: "linear-gradient(135deg,#4f7cff,#bf5af2)", top: 1440 },
  ];
  const urlOf = (v) => "https://www.youtube.com/watch?v=" + v.id;
  const YT = { cur: VIDS[0], pos: 108, playing: false, at: 0 };
  const ytPos = () => Math.min(YT.cur.dur, YT.pos + (YT.playing ? (performance.now() - YT.at) / 1000 : 0));
  function ytShow(v) {
    YT.cur = v; YT.pos = v === VIDS[0] ? 108 : 0; YT.at = performance.now();
    $("#ytThumb").src = v.thumb;
    $("#ytTitle").textContent = t(v.fr, v.en);
    $("#ytCh").textContent = v.ch;
    $("#ytSubs").textContent = t(`${v.subs} abonnés`, `${v.subs} subscribers`);
    $("#ytLikes").textContent = v.likes;
    $("#ytAv").textContent = v.ch[0];
    $("#ytAv").style.background = v.av;
    $("#ytUrl").value = urlOf(v);
    $("#ytShareUrl").value = "https://youtu.be/" + v.id;
    $("#ytWinTitle").textContent = `${t(v.fr, v.en)} - YouTube — Zen Browser`;
    $("#ytSharePop").hidden = true;
    $("#ytSide").innerHTML = VIDS.filter((x) => x !== v).map((x) => `<li data-id="${x.id}"><span class="yt-th"><img src="${x.thumb}" alt=""><i>${fmt(x.dur)}</i></span><div><b>${t(x.fr, x.en)}</b><span>${x.ch}</span></div></li>`).join("");
    if (WINS.youtube.open) sync();
  }
  $("#ytSide").addEventListener("click", (e) => { const li = e.target.closest("li"); if (li) ytShow(VIDS.find((v) => v.id === li.dataset.id)); });
  $("#ytPlay").addEventListener("click", () => {
    YT.pos = ytPos(); YT.at = performance.now(); YT.playing = !YT.playing;
    WINS.youtube.el.classList.toggle("yt-playing", YT.playing);
    if (YT.playing && P.playing) { P.pause(); toast(t("La musique se met en pause pendant la vidéo, comme sur ton PC.", "The music pauses during the video, just like on your PC.")); }
  });
  $("#ytSub").addEventListener("click", (e) => { const b = e.currentTarget; b.classList.toggle("on"); b.textContent = b.classList.contains("on") ? t("Abonné", "Subscribed") : t("S’abonner", "Subscribe"); });
  $("#ytLike").addEventListener("click", (e) => e.currentTarget.classList.toggle("on"));
  $("#ytShare").addEventListener("click", () => { $("#ytSharePop").hidden = !$("#ytSharePop").hidden; });
  $("#ytCopy").addEventListener("click", () => copyLink(urlOf(YT.cur), $("#ytCopy")));
  $("#ytShareCopy").addEventListener("click", () => copyLink($("#ytShareUrl").value, $("#ytShareCopy")));
  function copyLink(u, btn) {
    onCopy(u);
    if (btn) { btn.classList.add("copied"); setTimeout(() => btn.classList.remove("copied"), 1400); }
    toast(t("<b>Lien copié.</b> Regarde l’île : elle te propose de télécharger la vidéo.", "<b>Link copied.</b> Look at the island: it offers to download the video."), 3600);
  }
  (function ytTick() {
    if (WINS.youtube.open && visible) {
      const p = ytPos();
      if (p >= YT.cur.dur) { YT.playing = false; WINS.youtube.el.classList.remove("yt-playing"); }
      $("#ytProg").style.width = (p / YT.cur.dur) * 100 + "%";
      $("#ytTime").textContent = `${fmt(p)} / ${fmt(YT.cur.dur)}`;
    }
    setTimeout(ytTick, 500);
  })();
  // ce que l'île « analyse » quand on colle un lien de la page (yt-dlp dans la vraie appli)
  WI.host.probe = (url) => {
    const v = VIDS.find((x) => url.includes(x.id));
    if (!v) return null;
    const heights = [2160, 1440, 1080, 720, 480].filter((h) => h <= v.top);
    const mb = { 2160: 9.5, 1440: 5.2, 1080: 2.1, 720: 1.2, 480: 0.5 };
    return { url, id: v.id, title: t(v.fr, v.en), author: v.ch, duration: v.dur, live: false, playlist: null, thumb: abs(v.thumb), gif: v.dur < 600,
      videos: heights.map((h) => ({ h, size: Math.round(mb[h] * 1e6 * v.dur) })), audio: true, audio_size: Math.round(16000 * v.dur), subs: { lang: "fr", auto: true } };
  };
  WI.host.downloaded = (j) => toast(t(`<b>Téléchargé :</b> ${j.title}, dans ton dossier Téléchargements.`, `<b>Downloaded:</b> ${j.title}, in your Downloads folder.`), 3400);

  /* ============================================================ presse-papiers */
  function onCopy(txt, from) {
    txt = String(txt).trim();
    if (!txt) return;
    WI.clip.copy(txt);
    if (/youtube\.com|youtu\.be/.test(txt)) mission("yt");
    if (from === "notepad") {
      mission("notes");
      if (!onCopy.shown) { onCopy.shown = true; isl.peek(5200, "if(!S.clipOpen) document.querySelector('[data-tool=\"clip\"]').click()"); }
      toast(t("<b>Copié.</b> L’île garde tout ce que tu copies : survole-la, puis le presse-papiers.", "<b>Copied.</b> The island keeps everything you copy: hover it, then the clipboard."), 3600);
    }
  }
  desk.addEventListener("copy", (e) => {
    const a = document.activeElement;
    let txt = "";
    if (a && desk.contains(a) && (a.tagName === "TEXTAREA" || a.tagName === "INPUT") && a.type !== "password") txt = a.value.slice(a.selectionStart, a.selectionEnd);
    else txt = String(getSelection());
    const from = e.target.closest && e.target.closest(".win") ? e.target.closest(".win").dataset.app : "";
    setTimeout(() => onCopy(txt, from), 0);
  });

  /* ============================================================== Bloc-notes */
  const NOTE_FR = "Idées pour ce week-end\r\n\r\nResto samedi soir : 01 23 45 67 89\r\nAdresse : 12 rue des Lilas, 75011 Paris\r\nWi-Fi chez Inès : soleil-du-matin-42\r\n\r\nSélectionne une ligne puis Ctrl+C :\r\nl’île garde tout ce que tu copies.";
  const NOTE_EN = "Weekend ideas\r\n\r\nDinner Saturday: 01 23 45 67 89\r\nAddress: 12 rue des Lilas, 75011 Paris\r\nWi-Fi at Inès’s: morning-sun-42\r\n\r\nSelect a line, then Ctrl+C:\r\nthe island keeps everything you copy.";
  const npText = $("#npText");
  npText.value = t(NOTE_FR, NOTE_EN);

  /* ================================================================ Steam */
  const CODE = "4F7KQ";
  const steamStep = (s) => $$("#steamBox .st-step").forEach((x) => (x.hidden = x.dataset.step !== s));
  $("#steamLogin").addEventListener("click", async () => {
    steamStep("code");
    $("#steamWait").textContent = t("Envoi du code…", "Sending the code…");
    $("#steamCode").focus();
    await wait(2200);
    $("#steamWait").textContent = t("Code envoyé à t•••@gmail.com", "Code sent to t•••@gmail.com");
    mailArrives();
  });
  function mailArrives() {
    WI.clip.copy(CODE);
    isl.emit("secret", { source: "gmail", from: "Steam", subject: t("Ton code Steam Guard", "Your Steam Guard code"), code: CODE, link: null, copied: true });
    const li = document.createElement("li");
    li.className = "unread fresh";
    li.innerHTML = `<b>Steam</b><span><b>${t("Ton code Steam Guard", "Your Steam Guard code")}</b> — ${t("Voici le code dont tu as besoin pour te connecter :", "Here is the code you need to sign in:")} <b class="gm-code">${CODE}</b></span><time>${new Date().toLocaleTimeString(WI.lang, { hour: "2-digit", minute: "2-digit" })}</time>`;
    $("#gmList").prepend(li);
    $("#gmCount").textContent = $$("#gmList li.unread").length;
    $("#gmailBadge").hidden = false;
  }
  function steamTry(v) {
    if (String(v).trim().toUpperCase() === CODE) {
      $("#steamCode").value = CODE;
      setTimeout(() => { steamStep("ok"); mission("steam"); }, 350);
    }
  }
  $("#steamCode").addEventListener("input", (e) => steamTry(e.target.value));
  $("#steamPaste").addEventListener("click", () => steamTry(WI.clip.last));

  /* ================================================================ Gmail */
  const OPEN = {
    gmail() { $("#gmailBadge").hidden = true; },
    league() {},
  };
  const CLOSE = {};

  /* =============================================================== Discord */
  const av = (l, a, b) => { const c = document.createElement("canvas"); c.width = c.height = 96; const g = c.getContext("2d"); const gr = g.createLinearGradient(0, 0, 96, 96); gr.addColorStop(0, a); gr.addColorStop(1, b); g.fillStyle = gr; g.fillRect(0, 0, 96, 96); g.fillStyle = "rgba(255,255,255,.95)"; g.font = "600 46px Segoe UI, sans-serif"; g.textAlign = "center"; g.textBaseline = "middle"; g.fillText(l, 48, 52); return c.toDataURL(); };
  const MEMBERS = [
    { id: "1", name: "Lucas", avatar: av("L", "#f0a35e", "#e8556d") },
    { id: "2", name: "Inès", avatar: av("I", "#3ecf8e", "#1f8fbf") },
  ];
  const ME = { id: "0", name: t("Toi", "You"), avatar: av("T", "#5865f2", "#9b84ff") };
  const DC = { in: false, speaker: 1, t: 0 };
  function dcRender() {
    const list = DC.in ? [ME, ...MEMBERS] : MEMBERS;
    $("#dcMembers").innerHTML = list.map((m) => `<li class="${DC.in && list[DC.speaker] === m ? "talk" : ""}"><img src="${m.avatar}" alt=""><span>${m.name}</span></li>`).join("");
    $("#dcRtc").hidden = !DC.in;
    $("#dcJoin").classList.toggle("on", DC.in);
  }
  function dcEmit() {
    const list = [ME, ...MEMBERS];
    isl.emit("discord", { channel: { id: "42", name: t("⭐ · Les actifs", "⭐ · The regulars"), guild: t("La team", "The crew") }, me: "0", mute: false, deaf: false,
      members: list.map((m, i) => ({ ...m, speaking: i === DC.speaker })) });
  }
  $("#dcJoin").addEventListener("click", () => {
    if (DC.in) return;
    DC.in = true; DC.speaker = 1;
    dcRender(); dcEmit(); mission("discord");
    clearInterval(DC.t);
    DC.t = setInterval(() => { DC.speaker = DC.speaker === 1 ? 2 : DC.speaker === 2 ? (Math.random() < 0.4 ? 0 : 1) : 1; dcRender(); dcEmit(); }, 2300);
    setTimeout(() => {
      if (!DC.in) return;
      const msg = t("regarde le clip de la dernière game 😂", "check out the clip from last game 😂");
      isl.emit("notification", { id: Date.now(), app: "Discord", title: "Inès · #clips", body: msg, icon: abs("assets/apps/discord-app.png"), phone: false });
      const li = document.createElement("li");
      li.innerHTML = `<span class="dc-av" style="--g:linear-gradient(135deg,#3ecf8e,#1f8fbf)">I</span><div><b>Inès <time>${t("à l’instant", "just now")}</time></b><p>${msg}</p></div>`;
      $("#dcMsgs").appendChild(li);
    }, 7000);
  });
  $("#dcLeave").addEventListener("click", () => { DC.in = false; clearInterval(DC.t); dcRender(); isl.emit("discord", null); });
  dcRender();

  /* ============================================================ League */
  const LOLV = "assets/lol/";
  const champ = (n) => abs(LOLV + "champ-" + n + ".png");
  WI.lolPayload = (step) => {
    const base = { champ: "Darius", champ_icon: champ("Darius"), opp: "Garen", opp_icon: champ("Garen"), role: t("Haut", "Top"), wr: 53, style: t("Agressif", "Aggressive"), build: [], tips: [], loading: false };
    if (step === "pick") return { ...base, phase: "champ_select", champ: t("À toi", "Your pick"), champ_icon: null, wr: null,
      draft: { turn: "pick_turn", time_left: 27, my_locked: false, opp_uncertain: false, comp_notes: [t("3 AP en face", "3 AP enemies"), t("Garen top", "Garen top")],
        picks: [
          { champ_id: 122, name: "Darius", icon: champ("Darius"), wr: 53.1, reasons: [t("contre Garen", "counters Garen")], counter: true },
          { champ_id: 875, name: "Sett", icon: champ("Sett"), wr: 52.4, reasons: [t("dans ta liste", "in your pool")], counter: false },
          { champ_id: 82, name: "Mordekaiser", icon: champ("Mordekaiser"), wr: 51.8, reasons: [t("bon en 1v1", "strong 1v1")], counter: false },
        ], runes: null, skill_max: null, spells: [] } };
    if (step === "locked") return { ...base, phase: "champ_select",
      draft: { turn: "waiting", time_left: 14, my_locked: true, picks: [], comp_notes: [t("3 AP en face", "3 AP enemies")], skill_max: "Q", spells: ["Flash", t("Fantôme", "Ghost")],
        runes: { keystone: t("Conquérant", "Conqueror"), primary: t("Précision", "Precision"), secondary: t("Volonté", "Resolve"), status: t("prêtes", "ready"), applied: false } } };
    if (step === "applied") { const p = WI.lolPayload("locked"); p.draft.runes.applied = true; p.draft.runes.status = t("importées", "imported"); return p; }
    return base;
  };
  const LGAME = { key: "league", name: "League of Legends", icon: abs("assets/apps/league.png"), cover: null, since: Date.now(), last: Date.now() };
  WI.host.runes = () => WI.fire("runes");
  $("#lcPlay").addEventListener("click", async () => {
    const st = $("#lcState"), sub = $("#lcSub");
    $("#lcPlay").disabled = true;
    st.textContent = t("Recherche d’une partie…", "Finding a match…");
    sub.textContent = "0:00";
    let n = 0;
    const tm = setInterval(() => { sub.textContent = "0:0" + ++n; }, 1000);
    await wait(3200);
    clearInterval(tm);
    st.textContent = t("Partie trouvée !", "Match found!");
    sub.textContent = "";
    $("#lcAccept").hidden = false;
  });
  $("#lcAccept").addEventListener("click", () => {
    $("#lcAccept").hidden = true;
    $("#lcState").textContent = t("Sélection des champions", "Champ select");
    $("#lcSub").textContent = t("Regarde l’île : elle te propose les meilleurs choix contre Garen.", "Look at the island: it suggests the best picks against Garen.");
    $("#lcMore").hidden = false;
    isl.emit("game", { running: LGAME, last: LGAME });
    isl.emit("lol", WI.lolPayload("pick"));
    isl.peek(5000);
    mission("league");
  });
  CLOSE.league = () => {
    isl.emit("lol", null);
    isl.emit("game", { running: null, last: { ...LGAME, last: Date.now() } });
    $("#lcPlay").disabled = false;
    $("#lcState").textContent = t("Prêt à jouer", "Ready to play");
    $("#lcSub").textContent = t("L’île te coachera dès la sélection des champions.", "The island will coach you as soon as champ select starts.");
    $("#lcMore").hidden = true;
  };
  WI.on("runes", () => { if (WINS.league.open) isl.emit("lol", WI.lolPayload("applied")); });

  /* ================================================================ langue */
  WI.on("lang", () => {
    npText.value = t(NOTE_FR, NOTE_EN);
    ME.name = t("Toi", "You");
    ytShow(YT.cur);
    dcRender();
  });

  /* ============================================================ démarrage */
  ytShow(VIDS[0]);
  spRender();
  WI.lazy(desk, () => {
    isl.mount();
    bar.mount();
    // le bureau tel qu'on le trouve : Spotify et une vidéo YouTube ouverts
    openWin("youtube");
    openWin("spotify"); // au premier plan : c'est elle qu'on lance en premier
  });
})();
