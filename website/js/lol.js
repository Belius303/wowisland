/* WowIsland — sélection des champions de League of Legends, avec la vraie île qui coache.
   Déroulé : l'île propose 3 champions contre Garen → tu verrouilles → elle importe tes runes → en jeu, elle te souffle la suite. */
(() => {
  "use strict";
  const WI = window.WI, { $, $$, t } = WI;
  const cs = $("#cs"), wrap = $("#lolWrap");
  if (!cs) return;
  const scale = WI.fitStage(wrap);
  const abs = (u) => new URL(u, location.href).href;
  const L = "assets/lol/";
  const champ = (n) => L + "champ-" + n + ".png";

  const isl = new WI.Island($("#lolIsland"), "lol", { music: true });
  WI.clipIsland(isl);
  WI.hideTopWhile(cs);

  const REC = { Darius: "53,1 %", Sett: "52,4 %", Mordekaiser: "51,8 %" };
  const GRID = ["Darius", "Sett", "Mordekaiser", "Aatrox", "Renekton", "Jax", "Malphite", "Ornn", "KSante", "Gwen", "Volibear", "Nasus", "Shen", "Garen", "Fiora", "Camille", "Riven", "Illaoi"];
  const NAMES = { KSante: "K’Santé", Mordekaiser: "Mordekaiser" };
  const TAKEN = new Set(["Garen"]), BANNED = new Set(["Fiora", "Camille", "Riven", "Illaoi"]);
  $("#csGrid").innerHTML = GRID.map((c) => `<button class="cs-c${REC[c] ? " rec" : ""}${TAKEN.has(c) ? " taken" : ""}${BANNED.has(c) ? " banned" : ""}" data-c="${c}"${TAKEN.has(c) || BANNED.has(c) ? " disabled" : ""}><img src="${champ(c)}" alt="${NAMES[c] || c}" loading="lazy">${REC[c] ? `<em>${REC[c]}</em>` : ""}</button>`).join("");
  $("#csSpell2").src = $("#csSpell2b").src = L + "spell-SummonerHaste.png";

  const RUNES = [
    ["Precision", "tree"], ["Conqueror", "key"], ["Triumph"], ["LegendHaste"], ["LastStand"], ["sep"], ["Resolve", "tree"], ["Demolish"], ["Unflinching"],
  ];
  $("#csTree").innerHTML = RUNES.map(([r, k]) => (r === "sep" ? `<i class="sep"></i>` : `<span class="rn ${k || ""}" data-r="${r}"><img src="${L}rune-${r}.png" alt="" loading="lazy"></span>`)).join("");

  const item = (id, file, fr, en, owned) => ({ id, name: t(fr, en), icon: abs(L + "item-" + file + ".png"), owned });
  function ingame(name) {
    const build = [
      item(6631, "stridebreaker", "Estropieur", "Stridebreaker", true),
      item(3111, "mercury", "Sandales de Mercure", "Mercury’s Treads", true),
      item(3053, "steraks", "Gage de Sterak", "Sterak’s Gage", false),
      item(3742, "deadmans", "Plaque du mort", "Dead Man’s Plate", false),
    ];
    return {
      phase: "ingame", champ: name, champ_icon: abs(champ(name)), opp: "Garen", opp_icon: abs(champ("Garen")), role: t("Haut", "Top"), wr: 53, style: t("Agressif", "Aggressive"),
      loading: false, build, next: build[2], missing: 1200, enemy_ad_pct: 38, enemy_ap_pct: 62,
      tips: [
        { text: t("Garen a son ulti : recule sous 40 % de PV", "Garen has his ult: back off under 40% HP"), kind: "danger", prio: 70 },
        { text: t("Nashor dans 40 s : balise côté rivière", "Baron in 40s: ward the river"), kind: "obj", prio: 55 },
        { text: t("Prochain : Gage de Sterak (−1 200 po)", "Next: Sterak’s Gage (−1,200 gold)"), kind: "item", prio: 30 },
      ],
    };
  }
  const GAME = { key: "league", name: "League of Legends", icon: abs("assets/apps/league.png"), cover: null, since: Date.now(), last: Date.now() };

  /* ----------------------------------------------------------- déroulé */
  const S = { step: "idle", pick: null, time: 30, timer: 0, auto: [], ran: false };
  const later = (fn, ms) => S.auto.push(setTimeout(fn, ms));
  const clearAuto = () => { S.auto.forEach(clearTimeout); S.auto = []; };
  function setTimer(n) {
    S.time = n;
    $("#csTime").textContent = n;
    $("#csTimeBar").style.transform = `scaleX(${n / 30})`;
  }
  function tickTimer() {
    clearInterval(S.timer);
    S.timer = setInterval(() => {
      if (S.time <= 0) return;
      setTimer(S.time - 1);
      if (S.time === 0) { clearInterval(S.timer); if (S.step === "pick") { select(S.pick || "Darius"); lock(); } else if (S.step !== "game") startGame(); }
    }, 1000);
  }
  function reset() {
    clearAuto();
    clearInterval(S.timer);
    S.step = "idle"; S.pick = null;
    cs.className = "cs stage";
    setTimer(30);
    $("#csPhase").textContent = t("CHOISIS TON CHAMPION", "PICK YOUR CHAMPION");
    $("#csMeName").textContent = t("Choisit…", "Picking…");
    $("#csMeImg").src = champ("Darius");
    $("#csSplash").style.backgroundImage = "";
    $("#csLock").disabled = true;
    $("#csLock").textContent = t("VERROUILLER", "LOCK IN");
    $$(".cs-c").forEach((b) => b.classList.remove("sel"));
    $$(".rn").forEach((r) => r.classList.remove("in"));
    $("#csImported").classList.remove("on");
    $("#csReplay").hidden = true;
  }
  function start() {
    reset();
    S.step = "pick"; S.ran = true;
    cs.classList.add("picking");
    isl.emit("game", { running: GAME, last: GAME });
    isl.emit("lol", WI.lolPayload("pick"));
    isl.peek(3800); // assez pour lire le conseil, puis l'île se replie et libère la grille
    tickTimer();
    // si personne ne clique : l'île a conseillé Darius, on le prend
    later(() => { if (S.step === "pick" && !S.pick) select("Darius"); }, 6200);
    later(() => { if (S.step === "pick") lock(); }, 8600);
  }
  function select(c) {
    if (S.step !== "pick") return;
    S.pick = c;
    $$(".cs-c").forEach((b) => b.classList.toggle("sel", b.dataset.c === c));
    $("#csMeImg").src = champ(c);
    $("#csMeName").textContent = NAMES[c] || c;
    $("#csSplash").style.backgroundImage = c === "Darius" ? `url(${L}splash-Darius.jpg)` : `url(${champ(c)})`;
    cs.classList.toggle("blurry", c !== "Darius");
    $("#csLock").disabled = false;
  }
  function lock() {
    if (S.step !== "pick" || !S.pick) return;
    clearAuto();
    S.step = "locked";
    cs.classList.remove("picking");
    cs.classList.add("locked");
    $("#csLock").disabled = true;
    $("#csLock").textContent = t("VERROUILLÉ", "LOCKED IN");
    $("#csPhase").textContent = t("FINALISATION", "FINALIZATION");
    $("#csRuneName").textContent = `${NAMES[S.pick] || S.pick} · ${t("Haut", "Top")}`;
    const p = WI.lolPayload("locked");
    p.champ = NAMES[S.pick] || S.pick; p.champ_icon = abs(champ(S.pick));
    isl.emit("lol", p);
    isl.peek(5200);
    if (S.time > 14) setTimer(14);
    later(applyRunes, 3600); // sans clic sur « Appliquer » dans l'île, on le fait
  }
  function applyRunes() {
    if (S.step !== "locked") return;
    clearAuto();
    S.step = "runes";
    $$(".rn").forEach((r, i) => setTimeout(() => r.classList.add("in"), 120 + i * 140));
    setTimeout(() => $("#csImported").classList.add("on"), 120 + 9 * 140);
    const p = WI.lolPayload("applied");
    p.champ = NAMES[S.pick] || S.pick; p.champ_icon = abs(champ(S.pick));
    isl.emit("lol", p);
    later(startGame, 5200);
  }
  function startGame() {
    if (S.step === "game") return;
    clearAuto();
    clearInterval(S.timer);
    S.step = "game";
    setTimer(0);
    $("#csPhase").textContent = t("LA PARTIE COMMENCE", "THE GAME IS STARTING");
    cs.classList.add("ingame");
    isl.emit("lol", ingame(NAMES[S.pick] || S.pick || "Darius"));
    isl.peek(7000);
    later(() => { $("#csReplay").hidden = false; }, 1500);
  }

  $("#csGrid").addEventListener("click", (e) => { const b = e.target.closest(".cs-c"); if (b && !b.disabled) { clearAuto(); select(b.dataset.c); } });
  $("#csLock").addEventListener("click", lock);
  $("#csReplay").addEventListener("click", start);
  WI.on("runes", () => { if (S.step === "locked") applyRunes(); });
  WI.on("lang", () => { if (S.ran) setTimeout(start, 1200); });

  // démarre quand la scène est bien visible (une fois l'île chargée)
  let seen = false;
  new IntersectionObserver(([e]) => {
    if (e.intersectionRatio < 0.55) return;
    if (!seen) { seen = true; const go = () => (isl.ready ? start() : setTimeout(go, 300)); go(); }
  }, { threshold: [0, 0.55, 0.8] }).observe(cs);
  WI.lazy(cs, () => isl.mount(), "900px");
  reset();
})();
