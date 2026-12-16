//! Coach League of Legends Extrême (Champ Select via LCU + In-Game via Live Client Data + OP.GG MCP + Data Dragon).
//!
//! - Détecte LoL dès la Sélection de Champions (LCU local sur n'importe quel disque) :
//!   rôle opposé inféré en temps réel, counters directs, synergies alliés, équilibre AD/AP/Frontline,
//!   recommandations de picks, ordre de max des sorts et IMPORT AUTOMATIQUE DES RUNES dans le client LoL.
//! - En partie : optimiseur d'items contextuel (champion + 5 ennemis + items achetés + ennemis fed)
//!   + coach macro/tactique percutant pour les 5 rôles (Jungle, Top, Mid, ADC, Support) + timers d'objectifs.

pub mod draft;
pub mod items;
pub mod lcu;
pub mod macro_coach;
pub mod opgg;

use crate::log;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const LIVE: &str = "https://127.0.0.1:2999/liveclientdata/allgamedata";
const DD: &str = "https://ddragon.leagueoflegends.com";

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Tip {
    pub text: String,
    /// lane | item | danger | obj | info
    pub kind: &'static str,
    pub prio: u8,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Item {
    pub id: u32,
    pub name: String,
    pub icon: String,
    pub owned: bool,
    /// Raison tactique si item situationnel (ex. "Anti-heal", "Anti-AP (Ahri 6/1)")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct ObjTimer {
    pub name: String,
    pub secs: u32,
    pub up: bool,
}

#[derive(Serialize, Clone, PartialEq, Default, Debug)]
pub struct Coach {
    /// "champ_select" | "ingame"
    pub phase: String,
    pub champ: String,
    pub champ_icon: String,
    pub opp: Option<String>,
    pub opp_icon: Option<String>,
    /// Top, Jungle, Mid, ADC, Support, ARAM…
    pub role: String,
    /// % de victoire de ton champion dans ce matchup (OP.GG)
    pub wr: Option<u32>,
    /// « Agressif », « Défensif »…
    pub style: Option<String>,
    /// Ordre de max des sorts (ex. "Q > W > E")
    pub skill_max: Option<String>,
    pub build: Vec<Item>,
    pub next: Option<Item>,
    /// or manquant pour le prochain item (0 = tu peux l'acheter)
    pub missing: Option<i64>,
    pub buyable_comp: Option<String>,
    /// Répartition dégâts adverses pondérée (0..100)
    pub enemy_ad_pct: Option<u32>,
    pub enemy_ap_pct: Option<u32>,
    /// Timers objectifs en direct
    pub objectives: Vec<ObjTimer>,
    /// Données spécifiques à la Sélection de Champions
    pub draft: Option<draft::DraftView>,
    /// triés du plus important au moins important
    pub tips: Vec<Tip>,
    /// astuce OP.GG contre l'adversaire de lane
    pub hint: Option<String>,
    /// stats OP.GG pas encore reçues
    pub loading: bool,
}

static STATE: Lazy<Mutex<Option<Coach>>> = Lazy::new(Default::default);
static FORCE_RUNES: AtomicBool = AtomicBool::new(false);

pub fn state() -> Option<Coach> {
    STATE.lock().clone()
}

/// Déclenche une ré-application manuelle des runes recommandées dans le client LoL (bouton UI).
pub fn request_apply_runes() -> Result<String, String> {
    let cur = STATE.lock().clone();
    if cur.as_ref().map(|c| c.phase != "champ_select").unwrap_or(true) {
        return Err("Disponible uniquement en sélection de champions".into());
    }
    FORCE_RUNES.store(true, Ordering::SeqCst);
    Ok("Application des runes…".into())
}

pub fn start(app: AppHandle) {
    std::thread::Builder::new().name("lol-coach".into()).spawn(move || run(app)).ok();
}

/// Client HTTPS pour les API locales Riot (127.0.0.1 : Live Client Data & LCU), certificats auto-signés.
fn local_agent() -> ureq::Agent {
    let mut b = ureq::AgentBuilder::new().timeout_connect(Duration::from_millis(500)).timeout(Duration::from_secs(3));
    if let Ok(tls) = native_tls::TlsConnector::builder()
        .danger_accept_invalid_certs(true)
        .danger_accept_invalid_hostnames(true)
        .build()
    {
        b = b.tls_connector(Arc::new(tls));
    }
    b.build()
}

fn in_league_game() -> bool {
    crate::games::state()
        .running
        .map(|g| g.name.to_lowercase().contains("league of legends"))
        .unwrap_or(false)
}

fn run(app: AppHandle) {
    let agent = local_agent();
    let mut stat: Option<Arc<Static>> = None;
    let mut sent: Option<Coach> = None;
    let mut logged = String::new();
    let mut cached_auth: Option<lcu::LcuAuth> = None;
    let mut last_rune_sig = String::new();
    let mut last_rune_res: Option<(bool, String)> = None;
    let mut last_cs_active = false;

    loop {
        // 1) Priorité : partie en cours (Live Client Data 127.0.0.1:2999)
        let live_data = if in_league_game() || sent.as_ref().map(|s| s.phase == "ingame").unwrap_or(false) || last_cs_active {
            agent.get(LIVE).call().ok().and_then(|r| r.into_json::<Value>().ok())
        } else {
            None
        };

        if let Some(data) = live_data {
            last_cs_active = false;
            last_rune_sig.clear();
            last_rune_res = None;
            if stat.is_none() {
                stat = load_static().map(Arc::new);
                if stat.is_none() {
                    log("coach LoL : Data Dragon injoignable");
                    std::thread::sleep(Duration::from_secs(8));
                    continue;
                }
            }
            let st = stat.as_ref().unwrap();
            if let Some(coach) = build_ingame(&data, st) {
                let tag = format!("ingame {} vs {}", coach.champ, coach.opp.as_deref().unwrap_or("?"));
                if tag != logged {
                    log(&format!("coach LoL : {tag} ({})", coach.role));
                    logged = tag;
                }
                if sent.as_ref() != Some(&coach) {
                    *STATE.lock() = Some(coach.clone());
                    let _ = app.emit("lol", Some(coach.clone()));
                    sent = Some(coach);
                }
            }
            std::thread::sleep(Duration::from_millis(1600));
            continue;
        }

        // 2) Sinon : vérifie le client LoL (LCU) → détection dès la Sélection de Champions !
        if cached_auth.is_none() {
            cached_auth = lcu::discover();
        }
        let mut in_cs = false;
        if let Some(auth) = cached_auth.clone() {
            match lcu::gameflow_phase(&agent, &auth) {
                Some(phase) if phase == "ChampSelect" => {
                    in_cs = true;
                    last_cs_active = true;
                    // Précharge Data Dragon + table Meta OP.GG dès l'entrée en Champ Select
                    if stat.is_none() {
                        stat = load_static().map(Arc::new);
                    }
                    let meta = opgg::meta_table();
                    if let (Some(st), Some(cs)) = (stat.as_ref(), lcu::champ_select(&agent, &auth)) {
                        let force = FORCE_RUNES.swap(false, Ordering::SeqCst);
                        let coach = build_champ_select(&cs, st, meta.as_deref(), &agent, Some(&auth), &mut last_rune_sig, &mut last_rune_res, force);
                        let tag = format!(
                            "draft {} vs {} ({})",
                            coach.champ,
                            coach.opp.as_deref().unwrap_or("?"),
                            coach.role
                        );
                        if tag != logged {
                            log(&format!("coach LoL : {tag}"));
                            logged = tag;
                        }
                        if sent.as_ref() != Some(&coach) {
                            *STATE.lock() = Some(coach.clone());
                            let _ = app.emit("lol", Some(coach.clone()));
                            sent = Some(coach);
                        }
                    }
                }
                Some(phase) if phase == "InProgress" || phase == "GameStart" => {
                    // Écran de chargement : garde la dernière carte draft brièvement jusqu'à ce que :2999 réponde
                    in_cs = true;
                    last_cs_active = true;
                }
                Some(_) => {
                    // Client ouvert en Lobby / Matchmaking / Fin de partie
                    last_cs_active = false;
                    last_rune_sig.clear();
                    last_rune_res = None;
                }
                None => {
                    // Client fermé ou redémarré : invalide le lockfile en cache
                    cached_auth = None;
                    last_cs_active = false;
                    last_rune_sig.clear();
                    last_rune_res = None;
                }
            }
        }

        if !in_cs && sent.take().is_some() {
            *STATE.lock() = None;
            opgg::clear_game_caches();
            logged.clear();
            let _ = app.emit("lol", Option::<Coach>::None);
        }

        std::thread::sleep(Duration::from_millis(if in_cs { 1200 } else { 2500 }));
    }
}

// ---------------------------------------------------------------------------
// Données statiques (Data Dragon : champions, items + stats armure/RM/HP, runes)
// ---------------------------------------------------------------------------

pub struct Champ {
    pub id: String,
    pub key: u64,
    pub name_en: String,
    pub tags: Vec<String>,
    pub attack: f64,
    pub magic: f64,
}

pub struct ItemData {
    pub name: String,
    pub total: i64,
    pub from: Vec<u32>,
    pub boots: bool,
    pub armor: f64,
    pub mr: f64,
}

pub struct Static {
    pub version: String,
    pub champs: HashMap<String, Champ>,
    pub by_key: HashMap<u64, String>,
    pub by_norm: HashMap<String, String>,
    pub items: HashMap<u32, ItemData>,
    pub runes: HashMap<u32, String>,
    pub styles: HashMap<u32, String>,
}

fn get_json(url: &str) -> Option<Value> {
    crate::http().get(url).timeout(Duration::from_secs(20)).call().ok()?.into_json().ok()
}

pub fn load_static() -> Option<Static> {
    let versions = get_json(&format!("{DD}/api/versions.json"))?;
    let version = versions.get(0)?.as_str()?.to_string();
    let ch = get_json(&format!("{DD}/cdn/{version}/data/en_US/champion.json"))?;
    let mut champs = HashMap::new();
    let mut by_key = HashMap::new();
    let mut by_norm = HashMap::new();
    for (id, c) in ch.get("data")?.as_object()? {
        let key: u64 = c["key"].as_str().and_then(|k| k.parse().ok()).unwrap_or(0);
        let name_en = c["name"].as_str().unwrap_or(id).to_string();
        if key > 0 {
            by_key.insert(key, id.clone());
        }
        by_norm.insert(opgg::norm_name(&name_en), id.clone());
        by_norm.insert(opgg::norm_name(id), id.clone());
        champs.insert(
            id.clone(),
            Champ {
                id: id.clone(),
                key,
                name_en,
                tags: c["tags"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default(),
                attack: c["info"]["attack"].as_f64().unwrap_or(0.0),
                magic: c["info"]["magic"].as_f64().unwrap_or(0.0),
            },
        );
    }

    let locale = opgg::dd_locale();
    let it = get_json(&format!("{DD}/cdn/{version}/data/{locale}/item.json"))?;
    let mut items = HashMap::new();
    for (id, v) in it.get("data")?.as_object()? {
        let Ok(id) = id.parse::<u32>() else { continue };
        let st = &v["stats"];
        items.insert(
            id,
            ItemData {
                name: v["name"].as_str().unwrap_or("").to_string(),
                total: v["gold"]["total"].as_i64().unwrap_or(0),
                from: v["from"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()?.parse().ok()).collect()).unwrap_or_default(),
                boots: v["tags"].as_array().map(|a| a.iter().any(|t| t == "Boots")).unwrap_or(false),
                armor: st["FlatArmorMod"].as_f64().unwrap_or(0.0),
                mr: st["FlatSpellBlockMod"].as_f64().unwrap_or(0.0),
            },
        );
    }

    // Noms localisés des runes & arbres (Data Dragon runesReforged.json)
    let mut runes = HashMap::new();
    let mut styles = HashMap::new();
    if let Some(rr) = get_json(&format!("{DD}/cdn/{version}/data/{locale}/runesReforged.json")).and_then(|v| v.as_array().cloned()) {
        for tree in rr {
            if let (Some(id), Some(nm)) = (tree["id"].as_u64(), tree["name"].as_str()) {
                styles.insert(id as u32, nm.to_string());
            }
            for slot in tree["slots"].as_array().into_iter().flatten() {
                for r in slot["runes"].as_array().into_iter().flatten() {
                    if let (Some(id), Some(nm)) = (r["id"].as_u64(), r["name"].as_str()) {
                        runes.insert(id as u32, nm.to_string());
                    }
                }
            }
        }
    }

    log(&format!("coach LoL : Data Dragon {version} ({} champions, {} items, {} runes)", champs.len(), items.len(), runes.len()));
    Some(Static { version, champs, by_key, by_norm, items, runes, styles })
}

impl Static {
    pub fn champ_icon(&self, id: &str) -> String {
        format!("{DD}/cdn/{}/img/champion/{id}.png", self.version)
    }
    pub fn by_key(&self, key: u64) -> Option<&Champ> {
        let id = self.by_key.get(&key)?;
        self.champs.get(id)
    }
    pub fn by_name_or_id(&self, s: &str) -> Option<&Champ> {
        self.champs.get(s).or_else(|| {
            let id = self.by_norm.get(&opgg::norm_name(s))?;
            self.champs.get(id)
        })
    }
    pub fn rune_name(&self, id: u32) -> Option<String> {
        self.runes.get(&id).cloned()
    }
    pub fn style_name(&self, id: u32) -> Option<String> {
        self.styles.get(&id).cloned()
    }
    pub fn item(&self, id: u32, owned: bool) -> Option<Item> {
        let d = self.items.get(&id)?;
        Some(Item { id, name: d.name.clone(), icon: format!("{DD}/cdn/{}/img/item/{id}.png", self.version), owned, reason: None })
    }
    /// Or qu'il reste à payer pour `id`, en déduisant les composants déjà possédés.
    pub fn cost_left(&self, id: u32, avail: &mut Vec<u32>) -> i64 {
        if let Some(i) = avail.iter().position(|&x| x == id) {
            avail.remove(i);
            return 0;
        }
        let Some(it) = self.items.get(&id) else { return 0 };
        let comps: i64 = it.from.iter().map(|c| self.items.get(c).map(|x| x.total).unwrap_or(0)).sum();
        (it.total - comps).max(0) + it.from.iter().map(|c| self.cost_left(*c, avail)).sum::<i64>()
    }
}

// ---------------------------------------------------------------------------
// Constructeur Champ Select
// ---------------------------------------------------------------------------

pub fn build_champ_select(
    cs: &lcu::ChampSelect,
    st: &Static,
    meta: Option<&opgg::MetaTable>,
    agent: &ureq::Agent,
    auth: Option<&lcu::LcuAuth>,
    last_rune_sig: &mut String,
    last_rune_res: &mut Option<(bool, String)>,
    force_runes: bool,
) -> Coach {
    let (draft_view, my_name, my_icon, opp_name, opp_icon, role, wr, style, _) =
        draft::evaluate_draft(cs, st, meta, agent, auth, last_rune_sig, last_rune_res, force_runes);

    // Construit un résumé compact ultra-percutant pour la pilule pendant la Champ Select
    let mut tips = Vec::new();
    if draft_view.my_locked {
        if let Some(r) = &draft_view.runes {
            let icon = if r.applied { "✓" } else { "…" };
            tips.push(Tip {
                text: format!(
                    "{} · {} {icon}",
                    opp_name.as_deref().map(|o| format!("vs {o}")).unwrap_or_else(|| role.clone()),
                    r.keystone
                ),
                kind: if r.applied { "lane" } else { "info" },
                prio: 80,
            });
        } else {
            tips.push(Tip {
                text: match &opp_name {
                    Some(o) => format!("vs {o} ({role}) — chargement runes…"),
                    None => format!("{role} verrouillé — chargement runes…"),
                },
                kind: "info",
                prio: 70,
            });
        }
    } else if draft_view.turn == "pick_turn" {
        if let Some(best) = draft_view.picks.first() {
            let why = best.reasons.first().cloned().unwrap_or_else(|| format!("{}%", best.wr));
            tips.push(Tip {
                text: format!("À TOI DE PICK → {} ({why})", best.name),
                kind: "item",
                prio: 95,
            });
        } else {
            tips.push(Tip { text: format!("À TOI DE PICK ({role})"), kind: "item", prio: 95 });
        }
    } else if let Some(o) = &opp_name {
        if let Some(best) = draft_view.picks.first() {
            tips.push(Tip {
                text: format!("{role} en face : {o} → Pick {}", best.name),
                kind: "lane",
                prio: 75,
            });
        } else {
            tips.push(Tip { text: format!("{role} en face : {o}"), kind: "info", prio: 65 });
        }
    } else if let Some(best) = draft_view.picks.first() {
        tips.push(Tip { text: format!("Draft {role} · Top pick : {}", best.name), kind: "info", prio: 55 });
    } else {
        tips.push(Tip { text: format!("Sélection de champions ({role})"), kind: "info", prio: 50 });
    }

    Coach {
        phase: "champ_select".into(),
        champ: my_name.unwrap_or_else(|| if role.is_empty() { "Draft".into() } else { role.clone() }),
        champ_icon: my_icon.unwrap_or_default(),
        opp: opp_name,
        opp_icon,
        role,
        wr,
        style,
        skill_max: draft_view.skill_max.clone(),
        draft: Some(draft_view),
        tips,
        loading: meta.is_none(),
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------
// Constructeur In-Game
// ---------------------------------------------------------------------------

fn champ_id_val(p: &Value) -> String {
    p["rawChampionName"].as_str().and_then(|s| s.rsplit('_').next()).unwrap_or("").to_string()
}

fn has_spell(p: &Value, spell: &str) -> bool {
    ["summonerSpellOne", "summonerSpellTwo"]
        .iter()
        .any(|k| p["summonerSpells"][k]["rawDisplayName"].as_str().map(|s| s.contains(spell)).unwrap_or(false))
}

fn num(v: &Value) -> i64 {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).unwrap_or(0)
}

pub fn build_ingame(d: &Value, st: &Static) -> Option<Coach> {
    let players = d["allPlayers"].as_array()?;
    let ap = &d["activePlayer"];
    let same = |p: &Value, k: &str, a: &str| {
        let x = ap[a].as_str().unwrap_or("");
        !x.is_empty() && p[k].as_str() == Some(x)
    };
    let me = players
        .iter()
        .find(|p| same(p, "riotId", "riotId") || same(p, "summonerName", "summonerName") || same(p, "riotIdGameName", "riotIdGameName"))?;
    let team = me["team"].as_str().unwrap_or("");
    let allies: Vec<&Value> = players.iter().filter(|p| p["team"].as_str() == Some(team) && !std::ptr::eq(*p, me)).collect();
    let enemies: Vec<&Value> = players.iter().filter(|p| p["team"].as_str() != Some(team)).collect();
    let mode = d["gameData"]["gameMode"].as_str().unwrap_or("CLASSIC").to_string();
    let t = d["gameData"]["gameTime"].as_f64().unwrap_or(0.0);
    let my_id = champ_id_val(me);

    let mut pos = me["position"].as_str().unwrap_or("").to_string();
    if pos.is_empty() && has_spell(me, "SummonerSmite") {
        pos = "JUNGLE".into();
    }
    let classic = mode == "CLASSIC";
    let opp = if classic && !pos.is_empty() {
        enemies.iter().find(|p| p["position"].as_str() == Some(pos.as_str())).copied()
    } else {
        None
    };
    let (role, opgg_pos) = match (classic, pos.as_str()) {
        (false, _) if mode == "ARAM" => ("ARAM", "mid"),
        (_, "TOP") => ("Top", "top"),
        (_, "JUNGLE") => ("Jungle", "jungle"),
        (_, "MIDDLE") => ("Mid", "mid"),
        (_, "BOTTOM") => ("ADC", "adc"),
        (_, "UTILITY") => ("Support", "support"),
        _ => ("", "none"),
    };
    let opp_id = opp.map(champ_id_val);
    let me_c = st.champs.get(&my_id);
    let opp_c = opp_id.as_deref().and_then(|o| st.champs.get(o));

    let m = me_c.and_then(|mc| {
        opgg::matchup_cached(
            &mc.name_en,
            &mc.id,
            opp_c.map(|o| o.name_en.as_str()),
            opp_c.map(|o| o.id.as_str()),
            opp_c.map(|o| o.key),
            opgg_pos,
            &mode,
        )
    });

    let owned: Vec<u32> = me["items"].as_array().map(|a| a.iter().filter_map(|i| i["itemID"].as_u64().map(|x| x as u32)).collect()).unwrap_or_default();
    let gold = ap["currentGold"].as_f64().unwrap_or(0.0) as i64;
    let lvl = num(&me["level"]);
    let eprof = items::analyze_enemies(&enemies, lvl, st);

    let plan = match &m {
        Some(md) => items::compute_build(me_c, &pos, md, &owned, gold, &eprof, st),
        None => items::BuildPlan { items: vec![], next: None, missing: None, buyable_comp: None, adapt_tip: None },
    };

    let (tips, objectives) = macro_coach::build_macro(
        d,
        me,
        opp,
        &allies,
        &enemies,
        players,
        team,
        &pos,
        &mode,
        t,
        m.as_deref(),
        &plan,
        &eprof,
    );

    Some(Coach {
        phase: "ingame".into(),
        champ: me["championName"].as_str().unwrap_or(&my_id).to_string(),
        champ_icon: st.champ_icon(&my_id),
        opp: opp.and_then(|o| o["championName"].as_str().map(String::from)),
        opp_icon: opp_id.as_deref().map(|o| st.champ_icon(o)),
        role: role.into(),
        wr: m.as_ref().and_then(|x| x.wr).map(|w| (w * 100.0).round() as u32),
        style: m.as_ref().and_then(|x| x.style.clone()),
        skill_max: m.as_ref().filter(|x| !x.skill_max.is_empty()).map(|x| x.skill_max.join(" > ")),
        build: plan.items,
        next: plan.next,
        missing: plan.missing,
        buyable_comp: plan.buyable_comp,
        enemy_ad_pct: Some(eprof.ad_pct),
        enemy_ap_pct: Some(eprof.ap_pct),
        objectives,
        draft: None,
        tips,
        hint: m.as_ref().and_then(|x| x.hint.clone()),
        loading: m.is_none(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn player(name: &str, champ_fr: &str, id: &str, team: &str, pos: &str, lvl: i64, k: i64, d: i64, cs: i64, items: &[u32], spell2: &str) -> Value {
        json!({
            "riotId": format!("{name}#EUW"), "riotIdGameName": name, "summonerName": name,
            "championName": champ_fr, "rawChampionName": format!("game_character_displayname_{id}"),
            "team": team, "position": pos, "level": lvl, "isDead": false, "respawnTimer": 0.0,
            "scores": {"kills": k, "deaths": d, "assists": 0, "creepScore": cs},
            "items": items.iter().map(|i| json!({"itemID": i})).collect::<Vec<_>>(),
            "summonerSpells": {
                "summonerSpellOne": {"rawDisplayName": "GeneratedTip_SummonerSpell_SummonerFlash_DisplayName"},
                "summonerSpellTwo": {"rawDisplayName": format!("GeneratedTip_SummonerSpell_{spell2}_DisplayName")}
            }
        })
    }

    #[test]
    fn parse_lcu_session_and_meta() {
        let raw = json!({
            "localPlayerCellId": 1,
            "myTeam": [
                {"cellId": 0, "championId": 157, "championPickIntent": 0, "assignedPosition": "middle", "spell1Id": 4, "spell2Id": 14},
                {"cellId": 1, "championId": 0, "championPickIntent": 0, "assignedPosition": "jungle", "spell1Id": 4, "spell2Id": 11}
            ],
            "theirTeam": [
                {"cellId": 5, "championId": 234, "championPickIntent": 0, "assignedPosition": "", "spell1Id": 0, "spell2Id": 0},
                {"cellId": 6, "championId": 103, "championPickIntent": 0, "assignedPosition": "", "spell1Id": 0, "spell2Id": 0}
            ],
            "actions": [[
                {"type": "ban", "actorCellId": 0, "completed": true, "isInProgress": false, "championId": 64},
                {"type": "pick", "actorCellId": 1, "completed": false, "isInProgress": true, "championId": 0}
            ]],
            "timer": {"phase": "BAN_PICK", "adjustedTimeLeftInPhase": 22000}
        });
        let cs = lcu::parse_champ_select(&raw).unwrap();
        assert!(cs.is_my_pick_turn);
        assert!(!cs.my_locked);
        assert_eq!(cs.bans, vec![64]);
        assert_eq!(cs.time_left_s, 22);
        assert_eq!(opgg::opgg_key("Dr. Mundo"), "DR_MUNDO");
        assert_eq!(opgg::opgg_key("K'Sante"), "KSANTE");
    }

    #[test]
    #[ignore]
    fn coach_live_full_suite() {
        let st = load_static().expect("ddragon");
        let meta = opgg::fetch_meta_sync().expect("meta");
        // 1. Test Champ Select : je suis Jungle, allié = Yasuo Mid + Darius Top (2 AD), ennemi a pick Viego + Ahri
        let raw_cs = json!({
            "localPlayerCellId": 1,
            "myTeam": [
                {"cellId": 0, "championId": 157, "championPickIntent": 0, "assignedPosition": "middle", "spell1Id": 4, "spell2Id": 14},
                {"cellId": 1, "championId": 0, "championPickIntent": 0, "assignedPosition": "jungle", "spell1Id": 4, "spell2Id": 11},
                {"cellId": 2, "championId": 122, "championPickIntent": 0, "assignedPosition": "top", "spell1Id": 4, "spell2Id": 12}
            ],
            "theirTeam": [
                {"cellId": 5, "championId": 234, "championPickIntent": 0, "assignedPosition": "", "spell1Id": 0, "spell2Id": 0},
                {"cellId": 6, "championId": 103, "championPickIntent": 0, "assignedPosition": "", "spell1Id": 0, "spell2Id": 0}
            ],
            "actions": [[{"type": "pick", "actorCellId": 1, "completed": false, "isInProgress": true, "championId": 0}]],
            "timer": {"phase": "BAN_PICK", "adjustedTimeLeftInPhase": 24000}
        });
        let cs = lcu::parse_champ_select(&raw_cs).unwrap();
        let agent = local_agent();
        let mut sig = String::new();
        let mut res = None;
        // 1er passage déclenche OP.GG counters + synergies en arrière-plan
        let _ = build_champ_select(&cs, &st, Some(&meta), &agent, None, &mut sig, &mut res, false);
        std::thread::sleep(Duration::from_secs(4));
        let dc = build_champ_select(&cs, &st, Some(&meta), &agent, None, &mut sig, &mut res, false);
        println!("=== CHAMP SELECT ===");
        println!("Role={} | Opp={:?} | CompNotes={:?}", dc.role, dc.opp, dc.draft.as_ref().unwrap().comp_notes);
        for p in &dc.draft.as_ref().unwrap().picks {
            println!("  REC: {} ({}% counter={}) -> {:?}", p.name, p.wr, p.counter, p.reasons);
        }
        assert_eq!(dc.opp.as_deref(), Some("Viego"));
        assert!(!dc.draft.as_ref().unwrap().picks.is_empty());

        // 2. Test In-Game Jungle : ennemi vient de prendre le Dragon + équipe lourde AP/Healers
        let g = json!({
            "activePlayer": {
                "riotId": "Moi#EUW", "summonerName": "Moi", "currentGold": 1500.0, "level": 7,
                "championStats": {"currentHealth": 900.0, "maxHealth": 1200.0}
            },
            "allPlayers": [
                player("Moi", "Lee Sin", "LeeSin", "ORDER", "JUNGLE", 7, 2, 1, 56, &[6692], "SummonerSmite"),
                player("TopAlly", "Darius", "Darius", "ORDER", "TOP", 8, 4, 0, 82, &[], "SummonerTeleport"),
                player("MidAlly", "Yasuo", "Yasuo", "ORDER", "MIDDLE", 7, 1, 2, 70, &[], "SummonerIgnite"),
                player("EnemyJgl", "Viego", "Viego", "CHAOS", "JUNGLE", 7, 2, 1, 60, &[], "SummonerSmite"),
                player("EnemyMid", "Ahri", "Ahri", "CHAOS", "MIDDLE", 8, 6, 1, 80, &[3020], "SummonerIgnite"),
                player("EnemyTop", "Vladimir", "Vladimir", "CHAOS", "TOP", 7, 1, 2, 65, &[], "SummonerTeleport"),
                player("EnemySup", "Soraka", "Soraka", "CHAOS", "UTILITY", 6, 0, 1, 10, &[], "SummonerHeal"),
                player("EnemyAdc", "Jinx", "Jinx", "CHAOS", "BOTTOM", 7, 1, 1, 75, &[], "SummonerHeal")
            ],
            "events": {"Events": [
                {"EventName": "GameStart", "EventTime": 0.0},
                {"EventName": "DragonKill", "EventTime": 465.0, "KillerName": "EnemyJgl"}
            ]},
            "gameData": {"gameMode": "CLASSIC", "gameTime": 480.0}
        });
        let _ = build_ingame(&g, &st);
        std::thread::sleep(Duration::from_secs(4));
        let ig = build_ingame(&g, &st).unwrap();
        println!("=== IN-GAME JUNGLE (post enemy Dragon) ===");
        println!("{} vs {:?} | AD {}% / AP {}% | Skill {:?}", ig.champ, ig.opp, ig.enemy_ad_pct.unwrap(), ig.enemy_ap_pct.unwrap(), ig.skill_max);
        println!("Build: {:?}", ig.build.iter().map(|i| format!("{}{}", i.name, i.reason.as_deref().map(|r| format!(" [{r}]")).unwrap_or_default())).collect::<Vec<_>>());
        println!("Objs: {:?}", ig.objectives);
        for t in &ig.tips {
            println!("  [{}:{}] {}", t.kind, t.prio, t.text);
        }
        assert!(ig.tips.iter().any(|t| t.text.contains("TOP") || t.text.contains("Drake")));
        assert!(ig.build.len() >= 4);
    }
}
