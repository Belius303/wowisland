//! Coach Macro & Tactique en jeu — Tous les 5 rôles (Jungle, Top, Mid, ADC, Support) + ARAM.
//! Exploite 100 % des données Live Client Data (événements Dragon/Larves/Héraut/Atakhan/Baron/Tours,
//! équipe qui a sécurisé chaque objectif, nombre d'alliés/ennemis morts, PV actuels, or en poche,
//! CS/min, win-condition alliée, menace assassin fed, et fenêtres de timing par rôle).

use crate::lol::items::{BuildPlan, EnemyAnalysis};
use crate::lol::opgg::MatchupData;
use crate::lol::{ObjTimer, Tip};
use serde_json::Value;
use std::collections::HashSet;

fn num(v: &Value) -> i64 {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).unwrap_or(0)
}

fn has_spell(p: &Value, spell: &str) -> bool {
    ["summonerSpellOne", "summonerSpellTwo"]
        .iter()
        .any(|k| p["summonerSpells"][k]["rawDisplayName"].as_str().map(|s| s.contains(spell)).unwrap_or(false))
}

fn player_matches_name(p: &Value, killer: &str) -> bool {
    if killer.is_empty() {
        return false;
    }
    for k in ["summonerName", "riotIdGameName", "riotId"] {
        if let Some(s) = p[k].as_str() {
            if s.eq_ignore_ascii_case(killer) || s.split('#').next().map(|n| n.eq_ignore_ascii_case(killer)).unwrap_or(false) {
                return true;
            }
        }
    }
    false
}

#[derive(Default)]
struct EventSummary {
    last_drake_t: Option<f64>,
    last_drake_enemy: bool,
    drake_count_us: u32,
    drake_count_them: u32,
    last_grubs_t: Option<f64>,
    last_grubs_enemy: bool,
    last_herald_t: Option<f64>,
    last_herald_enemy: bool,
    last_atakhan_t: Option<f64>,
    last_baron_t: Option<f64>,
    last_baron_enemy: bool,
    bot_t1_fallen: bool,
}

fn parse_events(d: &Value, my_team: &str, players: &[Value]) -> EventSummary {
    let mut ev = EventSummary::default();
    let is_enemy_killer = |killer: &str| -> Option<bool> {
        players
            .iter()
            .find(|p| player_matches_name(p, killer))
            .map(|p| p["team"].as_str() != Some(my_team))
    };
    for e in d["events"]["Events"].as_array().into_iter().flatten() {
        let name = e["EventName"].as_str().unwrap_or("");
        let et = e["EventTime"].as_f64().unwrap_or(0.0);
        let killer = e["KillerName"].as_str().unwrap_or("");
        match name {
            "DragonKill" => {
                let enemy = is_enemy_killer(killer).unwrap_or(false);
                ev.last_drake_t = Some(et);
                ev.last_drake_enemy = enemy;
                if enemy { ev.drake_count_them += 1; } else { ev.drake_count_us += 1; }
            }
            "HordeKill" => {
                ev.last_grubs_t = Some(et);
                ev.last_grubs_enemy = is_enemy_killer(killer).unwrap_or(false);
            }
            "HeraldKill" => {
                ev.last_herald_t = Some(et);
                ev.last_herald_enemy = is_enemy_killer(killer).unwrap_or(false);
            }
            "AtakhanKill" => {
                ev.last_atakhan_t = Some(et);
            }
            "BaronKill" => {
                ev.last_baron_t = Some(et);
                ev.last_baron_enemy = is_enemy_killer(killer).unwrap_or(false);
            }
            "TurretKilled" => {
                let turret = e["TurretKilled"].as_str().unwrap_or("");
                if turret.contains("_R_") || turret.contains("_L_03") && turret.contains("Bot") || turret.contains("Bot_L") || turret.contains("R_03") {
                    ev.bot_t1_fallen = true;
                }
            }
            _ => {}
        }
    }
    ev
}

pub fn build_macro(
    d: &Value,
    me: &Value,
    opp: Option<&Value>,
    allies: &[&Value],
    enemies: &[&Value],
    players: &[Value],
    my_team: &str,
    pos: &str,
    mode: &str,
    t: f64,
    m: Option<&MatchupData>,
    plan: &BuildPlan,
    eprof: &EnemyAnalysis,
) -> (Vec<Tip>, Vec<ObjTimer>) {
    let mut tips: Vec<Tip> = Vec::new();
    let mut tip = |text: String, kind: &'static str, prio: u8| tips.push(Tip { text, kind, prio });

    let classic = mode == "CLASSIC";
    let ap = &d["activePlayer"];
    let dead = me["isDead"].as_bool().unwrap_or(false);
    let lvl = num(&me["level"]);
    let gold = ap["currentGold"].as_f64().unwrap_or(0.0) as i64;
    let cur_hp = ap["championStats"]["currentHealth"].as_f64().unwrap_or(1000.0);
    let max_hp = ap["championStats"]["maxHealth"].as_f64().unwrap_or(1000.0).max(1.0);
    let hp_pct = cur_hp / max_hp;
    let my_k = num(&me["scores"]["kills"]);
    let my_d = num(&me["scores"]["deaths"]);
    let my_cs = num(&me["scores"]["creepScore"]);
    let cs_min = if t >= 120.0 { my_cs as f64 / (t / 60.0) } else { 0.0 };

    let next_name = plan.next.as_ref().map(|n| n.name.clone());
    let can_buy = plan.missing == Some(0);

    // -----------------------------------------------------------------------
    // 1. ACHATS & SURVIE / ÉCONOMIE (Priorité maximale si mort ou PV critiques + gros sac d'or)
    // -----------------------------------------------------------------------
    if dead {
        if let (Some(n), true) = (&next_name, can_buy) {
            let rsn = plan.next.as_ref().and_then(|x| x.reason.as_deref()).map(|r| format!(" ({r})")).unwrap_or_default();
            tip(format!("Achète {n}{rsn}"), "item", 98);
        } else if let Some(comp) = &plan.buyable_comp {
            tip(format!("Achète {comp} (vers {})", next_name.as_deref().unwrap_or("prochain item")), "item", 90);
        } else if let (Some(n), Some(miss)) = (&next_name, plan.missing) {
            tip(format!("{n} : manque {miss} po"), "item", 55);
        }
    } else {
        if let (Some(n), true) = (&next_name, can_buy) {
            if mode == "ARAM" {
                tip(format!("{n} achetable à ta mort"), "item", 35);
            } else if hp_pct < 0.55 {
                tip(format!("PV bas + {n} prêt → crash & RECALL !"), "item", 92);
            } else {
                tip(format!("Recall : {n} achetable !"), "item", 78);
            }
        } else if classic && hp_pct < 0.42 && gold >= 1250 && t > 180.0 {
            if let Some(comp) = &plan.buyable_comp {
                tip(format!("PV bas + {gold} po → RECALL ({comp})"), "danger", 88);
            } else {
                tip(format!("PV bas + {gold} po → crash & RECALL !"), "danger", 86);
            }
        } else if classic && my_k >= 4 && my_d <= 1 && gold >= 1650 {
            tip(format!("Gros shutdown + {gold} po : recall avant de te faire catch"), "danger", 76);
        }
    }

    // -----------------------------------------------------------------------
    // 2. ÉVÉNEMENTS TEMPS RÉEL, TIMERS OBJECTIFS & DÉCISIONS GO / NO-GO / CROSS-MAP
    // -----------------------------------------------------------------------
    let mut objectives = Vec::new();
    let ev = parse_events(d, my_team, players);

    let allies_dead = allies.iter().filter(|p| p["isDead"].as_bool().unwrap_or(false)).count() + usize::from(dead);
    let enemies_dead = enemies.iter().filter(|p| p["isDead"].as_bool().unwrap_or(false)).count();
    let ally_jgl = if pos == "JUNGLE" { Some(me) } else { allies.iter().copied().find(|p| p["position"] == "JUNGLE" || has_spell(p, "SummonerSmite")) };
    let opp_jgl = enemies.iter().copied().find(|p| p["position"] == "JUNGLE" || has_spell(p, "SummonerSmite"));
    let ally_jgl_dead = ally_jgl.map(|p| p["isDead"].as_bool().unwrap_or(false)).unwrap_or(false);
    let opp_jgl_dead = opp_jgl.map(|p| p["isDead"].as_bool().unwrap_or(false)).unwrap_or(false);
    let opp_jgl_respawn = opp_jgl.map(|p| p["respawnTimer"].as_f64().unwrap_or(0.0).round() as i64).unwrap_or(0);

    if classic {
        // Timers objectifs (patch S2025/2026)
        let drake_at = ev.last_drake_t.map(|x| x + 300.0).unwrap_or(300.0);
        let drake_rem = (drake_at - t).max(0.0).round() as u32;
        if ev.drake_count_us < 4 && ev.drake_count_them < 4 {
            objectives.push(ObjTimer { name: "Drake".into(), secs: drake_rem, up: t >= drake_at });
        } else {
            let elder_at = ev.last_drake_t.map(|x| x + 360.0).unwrap_or(t + 360.0);
            objectives.push(ObjTimer { name: "Ancestral".into(), secs: (elder_at - t).max(0.0).round() as u32, up: t >= elder_at });
        }

        if t < 15.0 * 60.0 && ev.last_grubs_t.is_none() {
            let grubs_at = 360.0; // 6:00
            objectives.push(ObjTimer { name: "Larves".into(), secs: (grubs_at - t).max(0.0).round() as u32, up: t >= grubs_at });
        } else if t < 24.5 * 60.0 && ev.last_herald_t.is_none() {
            let herald_at = 960.0; // 16:00
            objectives.push(ObjTimer { name: "Héraut".into(), secs: (herald_at - t).max(0.0).round() as u32, up: t >= herald_at });
        }

        if t >= 15.0 * 60.0 {
            let baron_at = ev.last_baron_t.map(|x| x + 360.0).unwrap_or(1500.0); // 25:00
            objectives.push(ObjTimer { name: "Nashor".into(), secs: (baron_at - t).max(0.0).round() as u32, up: t >= baron_at });
        }

        if !dead {
            // A) Réaction immédiate (< 30 s) quand l'ennemi sécurise un objectif → CROSS-MAP !
            if let Some(dt) = ev.last_drake_t {
                if ev.last_drake_enemy && t - dt <= 30.0 {
                    match pos {
                        "JUNGLE" => tip("Drake pris en face → punis TOP : vole sa jungle / Larves / gank Top !".into(), "obj", 94),
                        "TOP" => tip("Jungler ennemi vu Bot (Drake) → force trade / plates Top !".into(), "lane", 91),
                        "MIDDLE" => tip("Drake perdu → push Mid et décale Top pour cross-map !".into(), "obj", 88),
                        _ => tip("Drake perdu → reset propre, ne force pas un fight gratuit".into(), "danger", 85),
                    }
                }
            }
            let top_obj_t = ev.last_herald_t.filter(|_| ev.last_herald_enemy).or_else(|| ev.last_grubs_t.filter(|_| ev.last_grubs_enemy));
            if let Some(tt) = top_obj_t {
                if t - tt <= 30.0 {
                    match pos {
                        "JUNGLE" => tip("Objectif Top pris en face → prends le Drake libre ou dive Bot !".into(), "obj", 94),
                        "BOTTOM" | "UTILITY" => tip("Jungler ennemi vu Top → push agressif / plates / Drake !".into(), "lane", 90),
                        "TOP" => tip("Jungler ennemi Top : joue safe sous tour, évite le dive".into(), "danger", 88),
                        _ => tip("Jungler ennemi vu Top → prio Bot + Drake gratuit !".into(), "obj", 86),
                    }
                }
            }

            // B) Ace / gros surnombre (3+ ennemis morts)
            if enemies_dead >= 3 {
                tip(format!("{enemies_dead} ennemis morts → force Tour / Inhib / Objectif gratuit !"), "obj", 93);
            }

            // C) Jungler adverse mort → fenêtre gratuite pour TOUTE l'équipe !
            if opp_jgl_dead && opp_jgl_respawn >= 8 {
                if pos == "JUNGLE" {
                    let obj_up = objectives.iter().find(|o| o.up).map(|o| o.name.as_str()).unwrap_or("sa jungle");
                    tip(format!("Jungler adverse mort {opp_jgl_respawn}s → force {obj_up} / invade !"), "obj", 91);
                } else {
                    tip(format!("Jungler adverse mort {opp_jgl_respawn}s → 0 gank, joue agressif !"), "lane", 82);
                }
            }

            // D) Verdict clair FAIRE vs NE PAS FAIRE sur les objectifs actifs / imminents
            let drake_soon = (1.0..=55.0).contains(&(drake_at - t));
            let drake_up = t >= drake_at && t <= drake_at + 120.0;
            let baron_at = ev.last_baron_t.map(|x| x + 360.0).unwrap_or(1500.0);
            let baron_soon = t >= 1200.0 && (1.0..=55.0).contains(&(baron_at - t));
            let baron_up = t >= baron_at && t <= baron_at + 180.0;

            if drake_up || baron_up {
                let oname = if baron_up { "Nashor" } else { "Drake" };
                if allies_dead >= 2 || (ally_jgl_dead && pos != "TOP") {
                    let why = if ally_jgl_dead { "ton jungler est mort" } else { "infériorité numérique" };
                    tip(format!("NE FAIS PAS {oname} ({why}) → trade une tour / farm !"), "danger", 89);
                } else if enemies_dead >= 2 && !ally_jgl_dead {
                    tip(format!("Surnombre ({enemies_dead} morts) → FORCE {oname} maintenant !"), "obj", 87);
                }
            } else if drake_soon {
                let s = (drake_at - t).round() as i64;
                match pos {
                    "JUNGLE" => tip(format!("Drake dans {s}s : finis ton camp, recall & setup vision"), "obj", 72),
                    "UTILITY" => tip(format!("Drake dans {s}s : pose tes wards profondes + balise rivière"), "obj", 74),
                    "TOP" => {
                        if has_spell(me, "SummonerTeleport") {
                            tip(format!("Drake dans {s}s : push Top pour attirer (garde TP)"), "obj", 64);
                        } else {
                            tip(format!("Drake dans {s}s : pas de TP → groupe avec ta team !"), "obj", 68);
                        }
                    }
                    _ => tip(format!("Drake dans {s}s : prends la prio vague + recall avant"), "obj", 70),
                }
            } else if baron_soon {
                let s = (baron_at - t).round() as i64;
                match pos {
                    "UTILITY" => tip(format!("Nashor dans {s}s : contrôle la vision pit + tri-bush"), "obj", 75),
                    "TOP" if has_spell(me, "SummonerTeleport") => tip(format!("Nashor dans {s}s : split Bot (TP prête)"), "obj", 68),
                    _ => tip(format!("Nashor dans {s}s : recall, achète et prends la prio Mid/Top"), "obj", 72),
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // 3. COACHING SPÉCIFIQUE À CHAQUE RÔLE (JUNGLE / TOP / MID / ADC / SUPPORT)
    // -----------------------------------------------------------------------
    if classic && !dead {
        // Détection de la win-condition alliée (le carry le plus devant)
        let best_ally = allies
            .iter()
            .filter(|p| p["position"] != "UTILITY")
            .max_by_key(|p| num(&p["scores"]["kills"]) - num(&p["scores"]["deaths"]));

        match pos {
            "JUNGLE" => {
                let ocs = opp_jgl.map(|o| num(&o["scores"]["creepScore"])).unwrap_or(0);
                if t < 90.0 {
                    tip("Start 1:30 : décide full clear (3:30) ou 3-camps gank niv 3".into(), "lane", 62);
                } else if t < 215.0 {
                    tip("Cycle tes camps vers Carapateur 3:30 — garde 1 Smite !".into(), "lane", 66);
                } else if t >= 300.0 && t <= 370.0 && ev.last_grubs_t.is_none() {
                    tip("Larves à 6:00 : clear côté Top et prends la prio avec Top/Mid".into(), "obj", 74);
                } else if t > 240.0 && (ocs - my_cs >= 14 || (t > 360.0 && cs_min < 5.3)) {
                    let diff = (ocs - my_cs).max(0);
                    if diff >= 14 {
                        tip(format!("Retard de farm (-{diff} CS) : clear tes camps avant de gank !"), "lane", 68);
                    } else {
                        tip(format!("Rythme {cs_min:.1} CS/m : cycle ta jungle avant de forcer un gank"), "lane", 60);
                    }
                } else if let Some(ba) = best_ally {
                    let bk = num(&ba["scores"]["kills"]);
                    let bd = num(&ba["scores"]["deaths"]);
                    if bk >= 3 && bk >= bd + 2 {
                        let bname = ba["championName"].as_str().unwrap_or("ton carry");
                        let blane = match ba["position"].as_str().unwrap_or("") {
                            "TOP" => "Top",
                            "MIDDLE" => "Mid",
                            "BOTTOM" => "Bot",
                            _ => "",
                        };
                        tip(format!("Win-con : joue autour de {bname} {blane} ({bk}/{bd})"), "lane", 56);
                    }
                }
                // Si une lane ennemie est morte → plates / herald / invade
                if let Some(dead_e) = enemies.iter().find(|e| e["isDead"].as_bool().unwrap_or(false) && e["respawnTimer"].as_f64().unwrap_or(0.0) >= 12.0 && e["position"] != "JUNGLE") {
                    let elane = match dead_e["position"].as_str().unwrap_or("") {
                        "TOP" => "Top",
                        "MIDDLE" => "Mid",
                        "BOTTOM" => "Bot",
                        _ => "",
                    };
                    if !elane.is_empty() && t < 15.0 * 60.0 {
                        tip(format!("Ennemi {elane} mort → aide à crash + gratte des plates"), "lane", 63);
                    }
                }
            }
            "TOP" => {
                if (90.0..=135.0).contains(&t) && lvl == 1 {
                    tip("Rush niv 2 (1er mêlée vague 2) → trade fort si tu l'as avant !".into(), "lane", 74);
                } else if (170.0..=225.0).contains(&t) {
                    tip("3:15 : fenêtre de gank jungler adverse Top → ward rivière !".into(), "danger", 76);
                } else if (750.0..=835.0).contains(&t) {
                    tip("Plates tombent à 14:00 : push et récupère les dernières plates !".into(), "obj", 66);
                } else if t >= 900.0 {
                    if has_spell(me, "SummonerTeleport") {
                        tip("Macro Top : split-push à l'opposé du prochain objectif (TP prête)".into(), "lane", 52);
                    } else {
                        tip("Pas de TP : ne split pas trop loin avant un objectif majeur".into(), "lane", 52);
                    }
                }
            }
            "MIDDLE" => {
                if (165.0..=215.0).contains(&t) {
                    tip("Prends la prio Mid pour Carapateur 3:30 + attention gank !".into(), "obj", 74);
                } else if t >= 360.0 && t < 840.0 && lvl >= 6 {
                    if let Some(o) = opp {
                        if o["isDead"].as_bool().unwrap_or(false) {
                            tip("Mid adverse mort : crash la vague → plates ou roam Bot/Top !".into(), "lane", 84);
                        } else {
                            tip("Push ta vague Mid → roam vers ton jungler / ward raptors".into(), "lane", 48);
                        }
                    }
                } else if t >= 840.0 || ev.bot_t1_fallen {
                    tip("Midgame : swap en sidelane pour garder ton XP/farm solo !".into(), "lane", 54);
                }
            }
            "BOTTOM" => {
                if (90.0..=130.0).contains(&t) && lvl == 1 {
                    tip("Rush niv 2 Bot (3e mêlée vague 2) → all-in direct avant eux !".into(), "lane", 78);
                } else if (180.0..=225.0).contains(&t) {
                    tip("Timing gank Bot (3:15) : ward rivière, ne t'avance pas sans vision".into(), "danger", 72);
                } else if ev.bot_t1_fallen && t >= 720.0 && t <= 1200.0 {
                    tip("T1 Bot tombée → rotate Mid pour ouvrir la map + prio objectifs".into(), "obj", 66);
                }
                if let Some((anm, ak, ad, _, true)) = eprof.fed_threats.iter().find(|x| x.4) {
                    tip(format!("Assassin {anm} ({ak}/{ad}) fed : ne farm jamais seul sans vision"), "danger", 75);
                }
            }
            "UTILITY" => {
                if (90.0..=130.0).contains(&t) && lvl == 1 {
                    tip("Aide à push la 2e vague pour niv 2 Bot → engage direct !".into(), "lane", 76);
                } else if (315.0..=375.0).contains(&t) && ev.last_grubs_t.is_none() {
                    tip("Larves à 6:00 : après ton recall, roam Mid/Top pour le surnombre !".into(), "obj", 73);
                }
                if let Some(adc) = allies.iter().find(|p| p["position"] == "BOTTOM") {
                    let ak = num(&adc["scores"]["kills"]);
                    let ad = num(&adc["scores"]["deaths"]);
                    if ak >= 3 && ak >= ad + 2 && t >= 720.0 {
                        let anm = adc["championName"].as_str().unwrap_or("ton ADC");
                        tip(format!("Ton ADC {anm} ({ak}/{ad}) carry : colle-le pour peel en priorité"), "lane", 62);
                    }
                }
            }
            _ => {}
        }

        // -----------------------------------------------------------------------
        // 4. DUEL DE LANE (Top / Mid / ADC / Support)
        // -----------------------------------------------------------------------
        if let (Some(o), true) = (opp, pos != "JUNGLE") {
            let oname = o["championName"].as_str().unwrap_or("Adversaire");
            let olvl = num(&o["level"]);
            let (ok, od) = (num(&o["scores"]["kills"]), num(&o["scores"]["deaths"]));
            let lane_phase = t < 14.0 * 60.0;

            if o["isDead"].as_bool().unwrap_or(false) {
                let r = o["respawnTimer"].as_f64().unwrap_or(0.0).round() as i64;
                if r >= 7 {
                    let act = if lane_phase { "crash vague + plates + recall" } else { "push la tour / objectif" };
                    tip(format!("{oname} mort {r}s → {act} !"), "lane", 86);
                }
            }
            if lane_phase {
                if olvl >= 6 && lvl < 6 {
                    tip(format!("{oname} a son ulti (niv 6) : respecte sa range !"), "danger", 82);
                } else if lvl >= 6 && olvl < 6 {
                    tip(format!("Ulti avant {oname} → cherche l'all-in maintenant !"), "lane", 79);
                }
                if ok >= 2 && ok >= my_k + 2 {
                    tip(format!("{oname} est devant ({ok}/{od}) : farm safe sous tour, attends ton jungler"), "danger", 68);
                }
                if lvl <= 3 && t < 340.0 {
                    let adv = m.and_then(|x| x.adv_me.or(x.wr.map(|w| w >= 0.5)));
                    match adv {
                        Some(true) => tip(format!("Matchup favorable niv 1-3 : punis {oname} sur chaque last-hit"), "lane", 58),
                        Some(false) => tip(format!("Matchup dur niv 1-3 : respecte {oname}, lâche 2-3 CS pour garder tes PV"), "lane", 58),
                        None => {}
                    }
                } else if t > 180.0 {
                    let lead = (lvl - olvl) * 2 + (my_cs - num(&o["scores"]["creepScore"])) / 15 + (my_k - my_d) - (ok - od);
                    let s = match lead {
                        l if l >= 4 => format!("Gros avantage vs {oname} : freeze pour le priver d'XP ou dive"),
                        l if l >= 2 => "Avantage de lane : slow push 2 vagues → plates / dive".into(),
                        l if l <= -3 => format!("En retard vs {oname} : freeze devant ta tour, zéro trade long"),
                        _ => String::new(),
                    };
                    if !s.is_empty() {
                        tip(s, "lane", 44);
                    }
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // 5. ADAPTATION BUILD & PROCHAIN ITEM (bas de pile, toujours informatif)
    // -----------------------------------------------------------------------
    if let Some(adapt) = &plan.adapt_tip {
        if t > 300.0 {
            tip(format!("Adaptation : {adapt}"), "item", 46);
        }
    }
    if let (Some(n), Some(miss)) = (&next_name, plan.missing) {
        if miss > 0 && !dead {
            if let Some(comp) = &plan.buyable_comp {
                tip(format!("Prochain : {n} (-{miss} po · {comp} dispo)"), "item", 24);
            } else {
                tip(format!("Prochain : {n} (-{miss} po)"), "item", 22);
            }
        }
    }

    let mut seen = HashSet::new();
    tips.sort_by(|a, b| b.prio.cmp(&a.prio));
    tips.retain(|x| seen.insert(x.text.clone()));
    tips.truncate(4);
    (tips, objectives)
}
