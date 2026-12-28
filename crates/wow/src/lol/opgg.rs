//! Couche OP.GG MCP (https://mcp-api.op.gg/mcp) :
//! - Meta globale par rôle (les 5 rôles en 1 requête : winrate, pickrate, role_rate, tier) -> inférence des rôles adverses + pool meta
//! - Analyse champion (counters directs `weak_counters`, builds multi-cores, bottes, 4e/derniers items, runes, ordre des sorts, type AD/AP)
//! - Guide matchup précis (`lol_get_lane_matchup_guide` : runes du matchup, top 8 cores, bottes, style, avantage de lane, astuce)
//! - Synergies alliés (`lol_get_champion_synergies`)

use crate::log;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

const OPGG: &str = "https://mcp-api.op.gg/mcp";

pub fn dd_locale() -> &'static str {
    if crate::config::lang() == "en" { "en_US" } else { "fr_FR" }
}

/// Nom attendu par OP.GG : MAJUSCULES_SNAKE (« Dr. Mundo » → DR_MUNDO, « K'Sante » → KSANTE).
pub fn opgg_key(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_uppercase());
        } else if (c == ' ' || c == '&') && !s.ends_with('_') {
            s.push('_');
        }
    }
    s.trim_matches('_').to_string()
}

pub fn norm_name(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

fn call_opgg(tool: &str, args: Value) -> Option<String> {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}});
    let resp = crate::http()
        .post(OPGG)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json, text/event-stream")
        .timeout(Duration::from_secs(20))
        .send_string(&body.to_string())
        .ok()?;
    let mut b = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(resp.into_reader(), 8 << 20), &mut b).ok()?;
    let txt = String::from_utf8(b).unwrap_or_else(|e| e.into_bytes().iter().map(|&c| c as char).collect());
    let part = txt.lines().find_map(|l| l.strip_prefix("data:")).map(str::trim).unwrap_or(txt.trim());
    let v: Value = serde_json::from_str(part).ok()?;
    if v.get("error").is_some() {
        return None;
    }
    v["result"]["content"][0]["text"].as_str().map(String::from)
}

#[derive(Clone, Debug, Default)]
pub struct RuneSet {
    pub primary_page: u32,
    pub primary_runes: Vec<u32>,
    pub secondary_page: u32,
    pub secondary_runes: Vec<u32>,
    pub stat_mods: Vec<u32>,
    pub primary_name: String,
    pub keystone_name: String,
    pub secondary_name: String,
}

impl RuneSet {
    pub fn valid(&self) -> bool {
        self.primary_page > 0 && self.secondary_page > 0 && self.primary_runes.len() >= 4 && self.secondary_runes.len() >= 2 && self.stat_mods.len() >= 3
    }
    pub fn all_perks(&self) -> Vec<u32> {
        let mut p = Vec::with_capacity(9);
        p.extend(self.primary_runes.iter().take(4).copied());
        p.extend(self.secondary_runes.iter().take(2).copied());
        p.extend(self.stat_mods.iter().take(3).copied());
        p
    }
}

#[derive(Clone, Debug, Default)]
pub struct BuildVariant {
    pub ids: Vec<u32>,
    pub play: u64,
    pub win: u64,
}

impl BuildVariant {
    pub fn wr(&self) -> f64 {
        if self.play > 0 { self.win as f64 / self.play as f64 } else { 0.5 }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CounterEntry {
    pub champ_key: u64,
    pub play: u64,
    /// winrate du champion counter contre la cible (0.0..1.0)
    pub counter_wr: f64,
}

#[derive(Clone, Debug, Default)]
pub struct MatchupData {
    pub wr: Option<f64>,
    pub adv_me: Option<bool>,
    pub style: Option<String>,
    /// Plusieurs variantes de core 3 items (pour choisir la meilleure contre la comp adverse !)
    pub cores: Vec<BuildVariant>,
    /// Toutes les bottes viables du champion (Steelcaps, Mercs, Lucidity…)
    pub boots: Vec<BuildVariant>,
    /// Options de 4e item (OP.GG)
    pub fourth_items: Vec<BuildVariant>,
    /// Options de 5e/dernier item (OP.GG)
    pub last_items: Vec<BuildVariant>,
    pub runes: Option<RuneSet>,
    /// Ordre de max ex. ["Q", "W", "E"]
    pub skill_max: Vec<String>,
    pub spells: Vec<u32>,
    pub hint: Option<String>,
}

#[derive(Clone, Debug)]
pub struct MetaEntry {
    pub champ_name: String,
    pub win_rate: f64,
    pub tier: u32,
    pub rank: u32,
    pub is_rip: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MetaTable {
    /// role ("top"|"jungle"|"mid"|"adc"|"support") → liste triée par rang OP.GG
    pub by_role: HashMap<String, Vec<MetaEntry>>,
    /// norm_name(champ) → (role → (role_rate, pick_rate, win_rate, tier))
    pub by_champ: HashMap<String, HashMap<String, (f64, f64, f64, u32)>>,
}

#[derive(Clone, Debug)]
pub struct SynergyEntry {
    pub champ_key: u64,
    pub win_rate: f64,
    pub play: u64,
    pub tier: u32,
}

#[derive(Clone, Debug, Default)]
pub struct ChampCounters {
    /// Champions qui battent la cible (donc bons picks SI la cible est en face !)
    pub beaten_by: Vec<CounterEntry>,
    /// Champions battus par la cible (à éviter si la cible est en face !)
    pub beats: Vec<CounterEntry>,
}

// ---------- Caches thread-safe (TTL long, requêtes en arrière-plan non bloquantes) ----------

static META_CACHE: Lazy<Mutex<Option<(Instant, Arc<MetaTable>)>>> = Lazy::new(Default::default);
static META_LOADING: Lazy<Mutex<bool>> = Lazy::new(|| Mutex::new(false));
static MATCHUPS: Lazy<Mutex<HashMap<String, Option<Arc<MatchupData>>>>> = Lazy::new(Default::default);
static COUNTERS: Lazy<Mutex<HashMap<String, Option<Arc<ChampCounters>>>>> = Lazy::new(Default::default);
static SYNERGIES: Lazy<Mutex<HashMap<String, Option<Arc<Vec<SynergyEntry>>>>>> = Lazy::new(Default::default);

pub fn clear_game_caches() {
    MATCHUPS.lock().clear();
    COUNTERS.lock().clear();
    SYNERGIES.lock().clear();
}

fn ids_from_val(v: &Value) -> Vec<u32> {
    v["ids"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect()).unwrap_or_default()
}

fn parse_variants_json(arr: Option<&Vec<Value>>, max: usize) -> Vec<BuildVariant> {
    let mut out = Vec::new();
    for x in arr.into_iter().flatten().take(max) {
        let ids = ids_from_val(x);
        if !ids.is_empty() {
            out.push(BuildVariant {
                ids,
                play: x["play"].as_u64().unwrap_or(0),
                win: x["win"].as_u64().unwrap_or(0),
            });
        }
    }
    out
}

fn parse_rune_json(v: &Value) -> Option<RuneSet> {
    let u32_arr = |k: &str| -> Vec<u32> {
        v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect()).unwrap_or_default()
    };
    let rs = RuneSet {
        primary_page: v["primary_page_id"].as_u64().unwrap_or(0) as u32,
        primary_runes: u32_arr("primary_rune_ids"),
        secondary_page: v["secondary_page_id"].as_u64().unwrap_or(0) as u32,
        secondary_runes: u32_arr("secondary_rune_ids"),
        stat_mods: u32_arr("stat_mod_ids"),
        primary_name: v["primary_page_name"].as_str().unwrap_or("").to_string(),
        keystone_name: v["primary_rune_names"].get(0).and_then(|s| s.as_str()).unwrap_or("").to_string(),
        secondary_name: v["secondary_page_name"].as_str().unwrap_or("").to_string(),
    };
    rs.valid().then_some(rs)
}

fn parse_num_list(s: &str) -> Vec<u32> {
    s.split(',').filter_map(|x| x.trim().parse::<u32>().ok()).collect()
}

/// Parseur de `LolListLaneMetaChampions("en_US","all",Data(Positions([Top(...)],[Top(...)],...)))`.
/// Note : OP.GG réutilise le même nom de classe (`Top(...)`) pour les 5 listes ; l'ordre est donné par `class Positions: top,mid,jungle,adc,support`.
pub fn parse_meta_text(text: &str) -> MetaTable {
    static RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r#"[A-Za-z]+\("([^"]+)",(true|false),\d+,\d+,\d+,([0-9.]+),([0-9.]+),([0-9.]+),[0-9.]+,[0-9.]+,(\d+),(\d+),"#).unwrap()
    });
    let mut tbl = MetaTable::default();
    let roles: Vec<String> = text
        .lines()
        .find_map(|l| l.strip_prefix("class Positions:"))
        .map(|s| s.split(',').map(|x| x.trim().to_ascii_lowercase()).filter(|x| !x.is_empty()).collect())
        .filter(|v: &Vec<String>| !v.is_empty())
        .unwrap_or_else(|| vec!["top".into(), "mid".into(), "jungle".into(), "adc".into(), "support".into()]);

    let Some(body) = text.split("Positions(").nth(1) else { return tbl };
    let mut lists: Vec<&str> = Vec::new();
    let mut depth = 0i32;
    let mut start = None;
    for (idx, ch) in body.char_indices() {
        if ch == '[' {
            if depth == 0 {
                start = Some(idx);
            }
            depth += 1;
        } else if ch == ']' {
            depth -= 1;
            if depth == 0 {
                if let Some(s) = start.take() {
                    lists.push(&body[s..=idx]);
                }
            }
        }
    }

    for (i, slice) in lists.into_iter().enumerate() {
        let Some(role) = roles.get(i) else { break };
        for c in RE.captures_iter(slice) {
            let champ_name = c[1].to_string();
            let is_rip = &c[2] == "true";
            let win_rate: f64 = c[3].parse().unwrap_or(0.5);
            let pick_rate: f64 = c[4].parse().unwrap_or(0.0);
            let role_rate: f64 = c[5].parse().unwrap_or(0.0);
            let tier: u32 = c[6].parse().unwrap_or(5);
            let rank: u32 = c[7].parse().unwrap_or(99);
            tbl.by_champ
                .entry(norm_name(&champ_name))
                .or_default()
                .insert(role.clone(), (role_rate, pick_rate, win_rate, tier));
            tbl.by_role.entry(role.clone()).or_default().push(MetaEntry {
                champ_name,
                win_rate,
                tier,
                rank,
                is_rip,
            });
        }
    }
    for v in tbl.by_role.values_mut() {
        v.sort_by_key(|e| e.rank);
    }
    tbl
}

/// Retourne la table Meta OP.GG (les 5 rôles), ou déclenche son chargement en arrière-plan.
pub fn meta_table() -> Option<Arc<MetaTable>> {
    if let Some((at, tbl)) = META_CACHE.lock().as_ref() {
        if at.elapsed() < Duration::from_secs(3600) {
            return Some(tbl.clone());
        }
    }
    let mut loading = META_LOADING.lock();
    if *loading {
        return META_CACHE.lock().as_ref().map(|(_, t)| t.clone());
    }
    *loading = true;
    drop(loading);
    std::thread::spawn(|| {
        if let Some(txt) = call_opgg("lol_list_lane_meta_champions", json!({"lang": "en_US"})) {
            let tbl = parse_meta_text(&txt);
            let total: usize = tbl.by_role.values().map(|v| v.len()).sum();
            if total > 30 {
                log(&format!("coach LoL : OP.GG meta chargée ({total} entrées sur 5 rôles)"));
                *META_CACHE.lock() = Some((Instant::now(), Arc::new(tbl)));
            }
        }
        *META_LOADING.lock() = false;
    });
    META_CACHE.lock().as_ref().map(|(_, t)| t.clone())
}

/// Version synchrone (tests / préchargement).
#[cfg(test)]
pub fn fetch_meta_sync() -> Option<Arc<MetaTable>> {
    let txt = call_opgg("lol_list_lane_meta_champions", json!({"lang": "en_US"}))?;
    let tbl = Arc::new(parse_meta_text(&txt));
    *META_CACHE.lock() = Some((Instant::now(), tbl.clone()));
    Some(tbl)
}

/// Récupère le guide complet (runes, multi-cores, bottes, 4e/derniers items, ordre des sorts, avantage lane).
pub fn fetch_matchup_sync(me_name_en: &str, me_id: &str, opp_name_en: Option<&str>, opp_id: Option<&str>, opp_key: Option<u64>, pos: &str, mode: &str) -> MatchupData {
    let mut out = MatchupData::default();
    let pos_q = if pos.is_empty() || pos == "none" { "mid" } else { pos };

    // 1) Si on a un adversaire de lane en partie classique : guide matchup précis d'OP.GG
    if let (Some(on), Some(oid)) = (opp_name_en, opp_id) {
        if mode != "ARAM" {
            for (a, b) in [(opgg_key(me_name_en), opgg_key(on)), (me_id.to_uppercase(), oid.to_uppercase())] {
                let Some(text) = call_opgg(
                    "lol_get_lane_matchup_guide",
                    json!({"position": pos_q, "my_champion": a, "opponent_champion": b, "lang": dd_locale()}),
                ) else {
                    continue;
                };
                let Ok(v) = serde_json::from_str::<Value>(&text) else { continue };
                let d = &v["data"];
                if let Some(okey) = opp_key {
                    out.wr = d["counters"].as_array().and_then(|arr| arr.iter().find(|c| c["champion_id"].as_u64() == Some(okey))).and_then(|c| {
                        let (p, w) = (c["play"].as_f64()?, c["win"].as_f64()?);
                        (p >= 25.0).then(|| w / p)
                    });
                }
                let my_n = norm_name(v["my_champion"].as_str().unwrap_or(""));
                out.adv_me = d["lane_advantage_champion"].as_str().filter(|s| !s.is_empty()).map(|s| norm_name(s) == my_n);
                out.style = d["recommended_play_style"].as_str().map(|s| match s {
                    "aggressive" => "Agressif".to_string(),
                    "defensive" => "Défensif".to_string(),
                    "passive" => "Passif".to_string(),
                    "balanced" => "Équilibré".to_string(),
                    other => other.to_string(),
                });
                out.cores = parse_variants_json(d["core_items"].as_array(), 8);
                out.boots = parse_variants_json(d["boots"].as_array(), 5);
                out.last_items = parse_variants_json(d["last_items"].as_array(), 10);
                out.runes = d["runes"].get(0).and_then(parse_rune_json);
                if let Some(arr) = d["skill_masteries"].get(0).and_then(|s| s["ids"].as_array()) {
                    out.skill_max = arr.iter().filter_map(|x| x.as_str().map(String::from)).collect();
                }
                if let Some(sp) = d["summoner_spells"].get(0) {
                    out.spells = ids_from_val(sp);
                }
                out.hint = d["opponent_champion_tip"].as_str().filter(|s| !s.is_empty()).map(String::from);
                break;
            }
        }
    }

    // 2) Complément (ou mode sans adversaire / ARAM / 4e items manquants) via `lol_get_champion_analysis`
    if out.cores.is_empty() || out.runes.is_none() || out.fourth_items.is_empty() {
        let game_mode = if mode == "ARAM" { "aram" } else { "ranked" };
        let fields = [
            "data.core_items.{ids[],play,win}",
            "data.boots.{ids[],play,win}",
            "data.fourth_items[].{ids[],play,win}",
            "data.last_items[].{ids[],play,win}",
            "data.runes.{primary_page_id,primary_rune_ids[],secondary_page_id,secondary_rune_ids[],stat_mod_ids[],play,win}",
            "data.skill_masteries.{ids[],play,win}",
            "data.summoner_spells.{ids[],play,win}",
        ];
        for name in [opgg_key(me_name_en), me_id.to_uppercase()] {
            let Some(text) = call_opgg(
                "lol_get_champion_analysis",
                json!({"game_mode": game_mode, "champion": name, "position": pos_q, "lang": dd_locale(), "desired_output_fields": fields}),
            ) else {
                continue;
            };
            parse_analysis_into(&text, &mut out);
            if !out.cores.is_empty() || out.runes.is_some() {
                break;
            }
        }
    }

    out
}

/// Parseur de la sortie compacte de `lol_get_champion_analysis`.
fn parse_analysis_into(text: &str, out: &mut MatchupData) {
    static RE_CORE: Lazy<Regex> = Lazy::new(|| Regex::new(r"CoreItems\(\[([0-9,\s]*)\],(\d+),(\d+)\)").unwrap());
    static RE_RUNE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"Runes\((\d+),\[([0-9,\s]*)\],(\d+),\[([0-9,\s]*)\],\[([0-9,\s]*)\],(\d+),(\d+)\)").unwrap()
    });
    static RE_SKILL: Lazy<Regex> = Lazy::new(|| Regex::new(r#"SkillMasteries\(\["([QWE])","([QWE])","([QWE])"\]"#).unwrap());

    // Extrait toutes les listes CoreItems([...], play, win) dans l'ordre du schéma :
    // core_items (1), boots (1), fourth_items (liste), last_items (liste), summoner_spells (1)
    let all_items: Vec<BuildVariant> = RE_CORE
        .captures_iter(text)
        .map(|c| BuildVariant {
            ids: parse_num_list(&c[1]),
            play: c[2].parse().unwrap_or(0),
            win: c[3].parse().unwrap_or(0),
        })
        .filter(|v| !v.ids.is_empty())
        .collect();

    for v in all_items {
        if v.ids.len() >= 2 && v.ids.iter().all(|&id| id < 100) {
            // Summoner spells (ex. [4, 11])
            if out.spells.is_empty() {
                out.spells = v.ids;
            }
        } else if v.ids.len() >= 2 {
            // Core 3 items
            if out.cores.is_empty() {
                out.cores.push(v);
            }
        } else if v.ids.len() == 1 {
            let id = v.ids[0];
            // Bottes connues (3006, 3009, 3020, 3047, 3111, 3158, 3010…)
            if matches!(id, 3006 | 3009 | 3020 | 3047 | 3111 | 3158 | 3010 | 3013 | 3117 | 3008) {
                if !out.boots.iter().any(|b| b.ids.first() == Some(&id)) {
                    out.boots.push(v);
                }
            } else if id >= 2000 {
                if out.fourth_items.len() < 8 && !out.fourth_items.iter().any(|x| x.ids.first() == Some(&id)) {
                    out.fourth_items.push(v);
                } else if out.last_items.len() < 10 && !out.last_items.iter().any(|x| x.ids.first() == Some(&id)) {
                    out.last_items.push(v);
                }
            }
        }
    }

    if out.runes.is_none() {
        if let Some(c) = RE_RUNE.captures(text) {
            let rs = RuneSet {
                primary_page: c[1].parse().unwrap_or(0),
                primary_runes: parse_num_list(&c[2]),
                secondary_page: c[3].parse().unwrap_or(0),
                secondary_runes: parse_num_list(&c[4]),
                stat_mods: parse_num_list(&c[5]),
                ..Default::default()
            };
            if rs.valid() {
                out.runes = Some(rs);
            }
        }
    }

    if out.skill_max.is_empty() {
        if let Some(c) = RE_SKILL.captures(text) {
            out.skill_max = vec![c[1].to_string(), c[2].to_string(), c[3].to_string()];
        }
    }
}

/// Matchup en cache (non bloquant : lance le fetch OP.GG en arrière-plan si absent).
pub fn matchup_cached(me_name_en: &str, me_id: &str, opp_name_en: Option<&str>, opp_id: Option<&str>, opp_key: Option<u64>, pos: &str, mode: &str) -> Option<Arc<MatchupData>> {
    let key = format!("{me_id}|{}|{pos}|{mode}", opp_id.unwrap_or(""));
    {
        let mut cache = MATCHUPS.lock();
        if let Some(entry) = cache.get(&key) {
            return entry.clone();
        }
        cache.insert(key.clone(), None);
    }
    let (mn, mi) = (me_name_en.to_string(), me_id.to_string());
    let on = opp_name_en.map(String::from);
    let oi = opp_id.map(String::from);
    let (pos_s, mode_s) = (pos.to_string(), mode.to_string());
    std::thread::spawn(move || {
        let m = fetch_matchup_sync(&mn, &mi, on.as_deref(), oi.as_deref(), opp_key, &pos_s, &mode_s);
        log(&format!(
            "coach LoL : OP.GG {mi} vs {} ({pos_s}) → {} cores, {} boots, runes={}, wr={:?}",
            oi.as_deref().unwrap_or("-"),
            m.cores.len(),
            m.boots.len(),
            m.runes.is_some(),
            m.wr
        ));
        MATCHUPS.lock().insert(key, Some(Arc::new(m)));
    });
    None
}

/// Parseur des counters OP.GG (`WeakCounter(id,"nom",play,win,wr)` = qui bat la cible ; `StrongCounter(...)` = battu par la cible).
pub fn parse_counters_text(text: &str) -> ChampCounters {
    static RE_WEAK: Lazy<Regex> = Lazy::new(|| Regex::new(r#"WeakCounter\((\d+),"[^"]+",(\d+),(\d+),([0-9.]+)"#).unwrap());
    static RE_STRONG: Lazy<Regex> = Lazy::new(|| Regex::new(r#"StrongCounter\((\d+),"[^"]+",(\d+),(\d+),(?:[0-9.]+,)?([0-9.]+)"#).unwrap());
    let beaten_by: Vec<CounterEntry> = RE_WEAK
        .captures_iter(text)
        .map(|c| {
            let play: u64 = c[2].parse().unwrap_or(0);
            let win: u64 = c[3].parse().unwrap_or(0);
            let wr: f64 = c[4].parse().unwrap_or_else(|_| if play > 0 { 1.0 - (win as f64 / play as f64) } else { 0.5 });
            CounterEntry { champ_key: c[1].parse().unwrap_or(0), play, counter_wr: wr }
        })
        .collect();
    let beats: Vec<CounterEntry> = RE_STRONG
        .captures_iter(text)
        .map(|c| {
            let play: u64 = c[2].parse().unwrap_or(0);
            let win: u64 = c[3].parse().unwrap_or(0);
            // win = victoires de la cible → winrate du challenger = 1 - win/play
            let wr = if play > 0 { 1.0 - (win as f64 / play as f64) } else { 0.45 };
            CounterEntry { champ_key: c[1].parse().unwrap_or(0), play, counter_wr: wr }
        })
        .collect();
    ChampCounters { beaten_by, beats }
}

/// Counters d'un champion adverse (`beaten_by` = meilleurs counter-picks contre lui !).
pub fn counters_cached(champ_name_en: &str, champ_id: &str, pos: &str) -> Option<Arc<ChampCounters>> {
    let pos_q = if pos.is_empty() || pos == "none" { "mid" } else { pos };
    let key = format!("{champ_id}|{pos_q}");
    {
        let mut cache = COUNTERS.lock();
        if let Some(entry) = cache.get(&key) {
            return entry.clone();
        }
        cache.insert(key.clone(), None);
    }
    let (cn, ci, ps) = (champ_name_en.to_string(), champ_id.to_string(), pos_q.to_string());
    std::thread::spawn(move || {
        let mut res = ChampCounters::default();
        let fields = [
            "data.weak_counters[].{champion_id,champion_name,play,win,win_rate}",
            "data.strong_counters",
        ];
        for nm in [opgg_key(&cn), ci.to_uppercase()] {
            if let Some(txt) = call_opgg(
                "lol_get_champion_analysis",
                json!({"game_mode": "ranked", "champion": nm, "position": ps, "lang": "en_US", "desired_output_fields": fields}),
            ) {
                res = parse_counters_text(&txt);
                if !res.beaten_by.is_empty() || !res.beats.is_empty() {
                    break;
                }
            }
        }
        log(&format!("coach LoL : counters OP.GG pour {ci} ({ps}) → {} counters trouvés", res.beaten_by.len()));
        COUNTERS.lock().insert(key, Some(Arc::new(res)));
    });
    None
}

/// Synergies OP.GG d'un allié (`ally_pos`) vers TON rôle (`my_pos`).
pub fn synergies_cached(ally_name_en: &str, ally_id: &str, ally_pos: &str, my_pos: &str) -> Option<Arc<Vec<SynergyEntry>>> {
    if ally_pos.is_empty() || my_pos.is_empty() || ally_pos == my_pos {
        return None;
    }
    let key = format!("{ally_id}|{ally_pos}|{my_pos}");
    {
        let mut cache = SYNERGIES.lock();
        if let Some(entry) = cache.get(&key) {
            return entry.clone();
        }
        cache.insert(key.clone(), None);
    }
    let (an, ai, ap, mp) = (ally_name_en.to_string(), ally_id.to_string(), ally_pos.to_string(), my_pos.to_string());
    std::thread::spawn(move || {
        static RE: Lazy<Regex> = Lazy::new(|| {
            Regex::new(r#"Synergie\(\d+,"[^"]+","[^"]+",(\d+),"([^"]+)","[^"]+",\d+,[0-9.-]+,(\d+),\d+,([0-9.]+),SynergyTierData\((\d+),"#).unwrap()
        });
        let mut out = Vec::new();
        for nm in [opgg_key(&an), ai.to_uppercase()] {
            if let Some(txt) = call_opgg(
                "lol_get_champion_synergies",
                json!({"champion": nm, "my_position": ap, "synergy_position": mp, "lang": "en_US"}),
            ) {
                out = RE
                    .captures_iter(&txt)
                    .map(|c| SynergyEntry {
                        champ_key: c[1].parse().unwrap_or(0),
                        play: c[3].parse().unwrap_or(0),
                        win_rate: c[4].parse().unwrap_or(0.5),
                        tier: c[5].parse().unwrap_or(3),
                    })
                    .filter(|s| s.play >= 80)
                    .collect();
                if !out.is_empty() {
                    break;
                }
            }
        }
        SYNERGIES.lock().insert(key, Some(Arc::new(out)));
    });
    None
}
