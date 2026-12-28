//! Moteur d'intelligence Champion Select (Draft) :
//! 1. Infère le rôle probable de chaque champion adverse (même quand LCU masque `assignedPosition`)
//!    via assignation optimale (maximum de vraisemblance sur les 5 rôles avec les `role_rate` OP.GG + Smite).
//! 2. Analyse l'équilibre des deux équipes (AD/AP, Tank/Engage, Tanks adverses, Soins, CC).
//! 3. Score les meilleurs picks disponibles pour TON rôle :
//!    Counter direct du vis-à-vis (OP.GG `weak_counters`) + Synergie alliés (OP.GG `synergies`)
//!    + Besoin de comp (AP/AD/Frontline/Anti-tank) + Force Meta du patch (OP.GG Tier/WR).
//! 4. Déclenche l'import automatique des meilleures runes OP.GG du matchup dans le client LoL via LCU.

use crate::lol::lcu::{ChampSelect, LcuAuth, Slot};
use crate::lol::opgg::{self, MetaTable, RuneSet};
use crate::lol::{Champ, Static};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

pub const ROLES: [&str; 5] = ["top", "jungle", "mid", "adc", "support"];

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct PickRec {
    pub champ_id: String,
    pub name: String,
    pub icon: String,
    pub wr: u32,
    pub counter: bool,
    /// Raisons courtes affichées en badge (ex. « Counter Viego 56% », « Équilibre AP », « Synergie Yasuo »)
    pub reasons: Vec<String>,
}

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct RuneStatus {
    pub keystone: String,
    pub primary: String,
    pub secondary: String,
    pub applied: bool,
    pub status: String,
}

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct DraftView {
    /// "pick_turn" | "ban_turn" | "waiting" | "locked"
    pub turn: String,
    pub time_left: u32,
    pub my_locked: bool,
    pub opp_uncertain: bool,
    /// Top 4 champions recommandés pour cette partie
    pub picks: Vec<PickRec>,
    /// Synthèse rapide de la comp alliée & ennemie (ex. "Team 3 AD → pick AP", "2 tanks en face")
    pub comp_notes: Vec<String>,
    pub runes: Option<RuneStatus>,
    /// Ordre de max des sorts (ex. "Q > W > E")
    pub skill_max: Option<String>,
    pub spells: Vec<String>,
}

/// Profils curatés pour comp & contre-picks (en complément de Data Dragon).
pub const TANK_ENGAGE: &[&str] = &[
    "Amumu", "Alistar", "Braum", "Chogath", "Galio", "Gnar", "Gragas", "JarvanIV", "KSante", "Leona",
    "Malphite", "Maokai", "Nautilus", "Nunu", "Ornn", "Poppy", "Rammus", "Rell", "Sejuani", "Sett",
    "Shen", "Sion", "Skarner", "TahmKench", "Thresh", "Volibear", "Wukong", "Zac", "Vi", "Hecarim", "Udyr",
];

pub const ANTI_TANK: &[&str] = &[
    "Lillia", "Gwen", "Brand", "Vayne", "KogMaw", "Kaisa", "Fiora", "Trundle", "Camille", "Darius",
    "Mordekaiser", "Cassiopeia", "Azir", "Varus", "Kindred", "Belveth", "Evelynn", "Kayn", "Vi",
    "Amumu", "Velkoz", "AurelionSol", "RedKayn", "MasterYi", "Udyr", "Smolder", "Malzahar", "Rumble",
];

pub const AP_CHAMPS: &[&str] = &[
    "Ahri", "Akali", "Amumu", "Anivia", "Annie", "AurelionSol", "Aurora", "Azir", "Brand", "Cassiopeia",
    "Chogath", "Diana", "Ekko", "Elise", "Evelynn", "Fiddlesticks", "Fizz", "Galio", "Gragas", "Gwen",
    "Heimerdinger", "Hwei", "Karthus", "Kassadin", "Katarina", "Kennen", "Leblanc", "Lillia", "Lissandra",
    "Lux", "Malphite", "Malzahar", "Maokai", "Mel", "Mordekaiser", "Morgana", "Neeko", "Nidalee", "Orianna",
    "Rumble", "Ryze", "Seraphine", "Singed", "Swain", "Sylas", "Syndra", "Taliyah", "Teemo", "TwistedFate",
    "Veigar", "Velkoz", "Vex", "Viktor", "Vladimir", "Xerath", "Zac", "Ziggs", "Zoe", "Zyra",
];

pub const AD_CHAMPS: &[&str] = &[
    "Aatrox", "Akshan", "Ambessa", "Aphelios", "Ashe", "Belveth", "Briar", "Caitlyn", "Camille", "Darius",
    "Draven", "Ezreal", "Fiora", "Gangplank", "Garen", "Gnar", "Graves", "Hecarim", "Illaoi", "Irelia",
    "JarvanIV", "Jayce", "Jhin", "Jinx", "Kalista", "Kayn", "Khazix", "Kindred", "Kled", "KSante",
    "LeeSin", "Lucian", "MasterYi", "MissFortune", "Naafiri", "Nilah", "Nocturne", "Olaf", "Pantheon",
    "Pyke", "Qiyana", "Quinn", "RekSai", "Renekton", "Rengar", "Riven", "Samira", "Senna", "Sett",
    "Sivir", "Smolder", "Talon", "Tristana", "Trundle", "Tryndamere", "Urgot", "Varus", "Vayne", "Vi",
    "Viego", "Xayah", "XinZhao", "Yasuo", "Yone", "Yorick", "Yunara", "Zed", "Zeri",
];

pub fn is_ap(c: &Champ) -> bool {
    if AP_CHAMPS.contains(&c.id.as_str()) {
        return true;
    }
    if AD_CHAMPS.contains(&c.id.as_str()) {
        return false;
    }
    c.magic > c.attack + 1.0
}

pub fn is_ad(c: &Champ) -> bool {
    if AD_CHAMPS.contains(&c.id.as_str()) {
        return true;
    }
    if AP_CHAMPS.contains(&c.id.as_str()) {
        return false;
    }
    c.attack >= c.magic
}

pub fn is_tank_engage(c: &Champ) -> bool {
    TANK_ENGAGE.contains(&c.id.as_str()) || c.tags.iter().any(|t| t == "Tank")
}

pub fn is_anti_tank(c: &Champ) -> bool {
    ANTI_TANK.contains(&c.id.as_str())
}

pub fn role_label(pos: &str) -> &'static str {
    match pos {
        "top" => "Top",
        "jungle" => "Jungle",
        "mid" => "Mid",
        "adc" => "ADC",
        "support" => "Support",
        _ => "",
    }
}

pub fn spell_name(id: u32) -> Option<&'static str> {
    Some(match id {
        4 => "Flash",
        11 => "Smite",
        12 => "TP",
        14 => "Ignite",
        6 => "Ghost",
        7 => "Heal",
        3 => "Exhaust",
        21 => "Barrier",
        1 => "Cleanse",
        _ => return None,
    })
}

/// Calcule le score d'affinité d'un slot ennemi pour chacun des 5 rôles.
fn slot_role_scores(slot: &Slot, ch: &Champ, meta: Option<&MetaTable>) -> [f64; 5] {
    let mut sc = [0.001f64; 5];
    if !slot.position.is_empty() {
        for (i, r) in ROLES.iter().enumerate() {
            if *r == slot.position {
                sc[i] = 100.0;
            }
        }
        return sc;
    }
    // Smite = certitude quasi absolue que c'est le Jungler
    if slot.spell1 == 11 || slot.spell2 == 11 {
        sc[1] = 80.0;
        return sc;
    }
    if let Some(m) = meta {
        if let Some(map) = m.by_champ.get(&opgg::norm_name(&ch.name_en)).or_else(|| m.by_champ.get(&opgg::norm_name(&ch.id))) {
            for (i, r) in ROLES.iter().enumerate() {
                if let Some(&(role_rate, pick_rate, _, _)) = map.get(*r) {
                    // role_rate domine (ex. Ahri 0.96 mid vs 0.02 sup), pondéré par pick_rate
                    sc[i] = (role_rate * (0.35 + pick_rate.sqrt())).max(0.002);
                }
            }
            return sc;
        }
    }
    // Repli Data Dragon si champion hors top meta OP.GG
    for tag in &ch.tags {
        match tag.as_str() {
            "Marksman" => sc[3] += 0.6,
            "Support" => sc[4] += 0.65,
            "Mage" => {
                sc[2] += 0.45;
                sc[4] += 0.15;
            }
            "Assassin" => {
                sc[2] += 0.35;
                sc[1] += 0.30;
            }
            "Fighter" => {
                sc[0] += 0.38;
                sc[1] += 0.28;
            }
            "Tank" => {
                sc[0] += 0.32;
                sc[1] += 0.24;
                sc[4] += 0.24;
            }
            _ => {}
        }
    }
    sc
}

/// Assignation optimale des champions adverses révélés aux 5 rôles (maximum de vraisemblance exacte, <= 120 perms).
/// Retourne `role → (Champ, plausible)` : ne force pas un champion 99 % Mid en Jungle si le Jungler n'est pas encore pick !
pub fn infer_enemy_roles<'a>(enemies: &[Slot], st: &'a Static, meta: Option<&MetaTable>) -> HashMap<&'static str, (&'a Champ, bool)> {
    let revealed: Vec<(&Slot, &'a Champ, [f64; 5])> = enemies
        .iter()
        .filter_map(|s| {
            let cid = if s.champ_id > 0 { s.champ_id } else { return None };
            let ch = st.by_key(cid)?;
            Some((s, ch, slot_role_scores(s, ch, meta)))
        })
        .collect();
    if revealed.is_empty() {
        return HashMap::new();
    }

    let mut best_score = -1.0f64;
    let mut best_assign: Vec<usize> = Vec::new();
    let mut cur: Vec<usize> = Vec::with_capacity(revealed.len());
    let mut used = [false; 5];

    fn dfs(idx: usize, revealed: &[(&Slot, &Champ, [f64; 5])], used: &mut [bool; 5], cur: &mut Vec<usize>, sum: f64, best_score: &mut f64, best_assign: &mut Vec<usize>) {
        if idx == revealed.len() {
            if sum > *best_score {
                *best_score = sum;
                *best_assign = cur.clone();
            }
            return;
        }
        for r in 0..5 {
            if !used[r] {
                used[r] = true;
                cur.push(r);
                // log-vraisemblance adoucie pour préférer des rôles plausibles pour TOUS les ennemis
                let v = (revealed[idx].2[r] + 0.01).ln();
                dfs(idx + 1, revealed, used, cur, sum + v, best_score, best_assign);
                cur.pop();
                used[r] = false;
            }
        }
    }

    dfs(0, &revealed, &mut used, &mut cur, 0.0, &mut best_score, &mut best_assign);

    let mut out = HashMap::new();
    for (idx, &role_idx) in best_assign.iter().enumerate() {
        let (_, ch, scores) = &revealed[idx];
        let raw = scores[role_idx];
        // Plausible si score >= 0.06 (ou si les 5 ennemis sont révélés : par élimination)
        let plausible = raw >= 0.06 || revealed.len() == 5;
        if plausible {
            out.insert(ROLES[role_idx], (*ch, raw >= 0.14 || revealed.len() == 5));
        }
    }
    out
}

/// Construit la vue complète Champion Select + recommandations de picks + auto-runes.
pub fn evaluate_draft(
    cs: &ChampSelect,
    st: &Static,
    meta: Option<&MetaTable>,
    agent: &ureq::Agent,
    auth: Option<&LcuAuth>,
    last_rune_sig: &mut String,
    last_rune_result: &mut Option<(bool, String)>,
    force_runes: bool,
) -> (DraftView, Option<String>, Option<String>, Option<String>, Option<String>, String, Option<u32>, Option<String>, Option<RuneSet>) {
    let me_slot = cs.me();
    let my_pos = me_slot
        .map(|s| {
            if !s.position.is_empty() {
                s.position.clone()
            } else if s.spell1 == 11 || s.spell2 == 11 {
                "jungle".to_string()
            } else {
                String::new()
            }
        })
        .unwrap_or_default();

    let my_champ_key = me_slot.map(|s| if s.champ_id > 0 { s.champ_id } else { s.intent_id }).unwrap_or(0);
    let my_champ = (my_champ_key > 0).then(|| st.by_key(my_champ_key)).flatten();

    // 1) Inférence des rôles adverses
    let enemy_roles = infer_enemy_roles(&cs.their_team, st, meta);
    let (opp_champ, opp_confident) = if !my_pos.is_empty() {
        enemy_roles.get(my_pos.as_str()).copied().map(|(c, ok)| (Some(c), ok)).unwrap_or((None, true))
    } else {
        (None, true)
    };

    // 2) Analyse des compositions alliée (hors moi) & ennemie
    let allies: Vec<(&Slot, &Champ)> = cs
        .my_team
        .iter()
        .filter(|s| s.cell_id != cs.local_cell)
        .filter_map(|s| {
            let cid = if s.champ_id > 0 { s.champ_id } else { s.intent_id };
            (cid > 0).then(|| st.by_key(cid).map(|c| (s, c))).flatten()
        })
        .collect();
    let enemies: Vec<&Champ> = cs
        .their_team
        .iter()
        .filter_map(|s| (s.champ_id > 0).then(|| st.by_key(s.champ_id)).flatten())
        .collect();

    let ally_ad = allies.iter().filter(|(_, c)| is_ad(c)).count();
    let ally_ap = allies.iter().filter(|(_, c)| is_ap(c)).count();
    let ally_tanks = allies.iter().filter(|(_, c)| is_tank_engage(c)).count();
    let enemy_tanks = enemies.iter().filter(|c| is_tank_engage(c)).count();
    let enemy_ad = enemies.iter().filter(|c| is_ad(c)).count();
    let enemy_ap = enemies.iter().filter(|c| is_ap(c)).count();
    let enemy_healers = enemies.iter().filter(|c| crate::lol::items::HEALERS.contains(&c.id.as_str())).count();

    let need_ap = ally_ad >= 2 && ally_ap == 0;
    let need_ad = ally_ap >= 2 && ally_ad == 0;
    let need_frontline = allies.len() >= 2 && ally_tanks == 0;
    let need_anti_tank = enemy_tanks >= 2;

    let mut comp_notes = Vec::new();
    if let Some(o) = opp_champ {
        let lbl = role_label(&my_pos);
        comp_notes.push(format!("{lbl} adverse : {}{}", o.name_en, if opp_confident { "" } else { " (probable)" }));
    } else if !my_pos.is_empty() {
        comp_notes.push(format!("{} adverse pas encore pick", role_label(&my_pos)));
    }
    if need_ap {
        comp_notes.push(format!("Team déjà {ally_ad} AD → pick AP conseillé"));
    } else if need_ad {
        comp_notes.push(format!("Team déjà {ally_ap} AP → pick AD conseillé"));
    }
    if need_frontline {
        comp_notes.push("0 frontline dans ta team → Tank/Engage fort".into());
    }
    if need_anti_tank {
        comp_notes.push(format!("{enemy_tanks} tanks en face → anti-tank / %PV fort"));
    }
    if enemy_healers >= 2 {
        comp_notes.push(format!("{enemy_healers} soigneurs en face → anti-heal à prévoir"));
    } else if enemy_ad >= 3 {
        comp_notes.push(format!("{enemy_ad} AD en face → armure très rentable"));
    } else if enemy_ap >= 3 {
        comp_notes.push(format!("{enemy_ap} AP en face → RM très rentable"));
    }

    // 3) Counters directs du vis-à-vis + Synergies alliés (OP.GG)
    let opp_counters = opp_champ.and_then(|o| opgg::counters_cached(&o.name_en, &o.id, &my_pos));
    let mut ally_syns: Vec<(String, std::sync::Arc<Vec<opgg::SynergyEntry>>)> = Vec::new();
    if !my_pos.is_empty() {
        for (slot, ch) in &allies {
            let apos = if !slot.position.is_empty() {
                slot.position.as_str()
            } else {
                ""
            };
            if !apos.is_empty() && apos != my_pos {
                if let Some(s) = opgg::synergies_cached(&ch.name_en, &ch.id, apos, &my_pos) {
                    ally_syns.push((ch.name_en.clone(), s));
                }
            }
        }
    }

    // 4) Recommandations de picks (si tu n'as pas encore verrouillé ton champion)
    let mut picks = Vec::new();
    if !cs.my_locked && !my_pos.is_empty() {
        let banned_or_taken = cs.unavailable();
        let mut cand_ids: HashSet<String> = HashSet::new();
        let mut meta_map: HashMap<String, &opgg::MetaEntry> = HashMap::new();

        if let Some(m) = meta {
            if let Some(list) = m.by_role.get(&my_pos) {
                for e in list.iter().filter(|e| !e.is_rip).take(28) {
                    if let Some(ch) = st.by_name_or_id(&e.champ_name) {
                        if !banned_or_taken.contains(&ch.key) {
                            cand_ids.insert(ch.id.clone());
                            meta_map.insert(ch.id.clone(), e);
                        }
                    }
                }
            }
        }
        // Ajoute les counters directs du vis-à-vis
        let mut counter_map: HashMap<u64, f64> = HashMap::new();
        let mut bad_vs_opp: HashSet<u64> = HashSet::new();
        if let Some(ct) = &opp_counters {
            for e in &ct.beaten_by {
                if e.play >= 60 && e.counter_wr >= 0.515 {
                    counter_map.insert(e.champ_key, e.counter_wr);
                    if let Some(ch) = st.by_key(e.champ_key) {
                        if !banned_or_taken.contains(&ch.key) {
                            cand_ids.insert(ch.id.clone());
                        }
                    }
                }
            }
            for e in &ct.beats {
                if e.play >= 60 && e.counter_wr <= 0.47 {
                    bad_vs_opp.insert(e.champ_key);
                }
            }
        }
        // Ajoute les meilleures synergies alliés
        for (_, syn_list) in &ally_syns {
            for s in syn_list.iter().take(6) {
                if let Some(ch) = st.by_key(s.champ_key) {
                    if !banned_or_taken.contains(&ch.key) {
                        cand_ids.insert(ch.id.clone());
                    }
                }
            }
        }

        let mut scored: Vec<(f64, PickRec)> = Vec::new();
        for cid in cand_ids {
            let Some(ch) = st.champs.get(&cid) else { continue };
            let mut score = 0.0f64;
            let mut reasons: Vec<String> = Vec::new();
            let mut is_counter = false;
            let mut display_wr = meta_map.get(&cid).map(|m| m.win_rate).unwrap_or(0.5);

            // Counter du vis-à-vis
            if let Some(&cwr) = counter_map.get(&ch.key) {
                score += (cwr - 0.50) * 280.0 + 12.0;
                is_counter = true;
                display_wr = cwr;
                if let Some(o) = opp_champ {
                    reasons.push(format!("Counter {} ({}%)", o.name_en, (cwr * 100.0).round() as u32));
                }
            } else if bad_vs_opp.contains(&ch.key) {
                score -= 22.0;
            }

            // Synergies OP.GG avec tes alliés
            let mut best_syn: Option<(String, f64)> = None;
            for (ally_name, syn_list) in &ally_syns {
                if let Some(s) = syn_list.iter().find(|x| x.champ_key == ch.key) {
                    let bonus = (s.win_rate - 0.49) * 140.0 + if s.tier <= 1 { 7.0 } else { 3.0 };
                    if bonus > 2.0 {
                        score += bonus;
                        if best_syn.as_ref().map(|(_, w)| s.win_rate > *w).unwrap_or(true) {
                            best_syn = Some((ally_name.clone(), s.win_rate));
                        }
                    }
                }
            }
            if let Some((an, _)) = best_syn {
                reasons.push(format!("Synergie {an}"));
            }

            // Équilibre de composition
            if need_ap {
                if is_ap(ch) {
                    score += 15.0;
                    reasons.push("Équilibre AP".into());
                } else {
                    score -= 7.0;
                }
            } else if need_ad {
                if is_ad(ch) {
                    score += 15.0;
                    reasons.push("Équilibre AD".into());
                } else {
                    score -= 7.0;
                }
            }
            if need_frontline && is_tank_engage(ch) {
                score += 11.0;
                reasons.push("Frontline/Engage".into());
            }
            if need_anti_tank && is_anti_tank(ch) {
                score += 10.0;
                reasons.push("Anti-tanks".into());
            }

            // Force Meta du patch OP.GG
            if let Some(m) = meta_map.get(&cid) {
                score += (m.win_rate - 0.50) * 115.0;
                score += match m.tier {
                    0 | 1 => 10.0,
                    2 => 5.0,
                    3 => 1.5,
                    _ => -2.0,
                };
                if reasons.is_empty() && m.tier <= 1 {
                    reasons.push(format!("Meta S+ ({}%)", (m.win_rate * 100.0).round() as u32));
                } else if reasons.is_empty() {
                    reasons.push(format!("Tier {} ({}%)", m.tier, (m.win_rate * 100.0).round() as u32));
                }
            }

            reasons.truncate(2);
            scored.push((
                score,
                PickRec {
                    champ_id: ch.id.clone(),
                    name: ch.name_en.clone(),
                    icon: st.champ_icon(&ch.id),
                    wr: (display_wr * 100.0).round() as u32,
                    counter: is_counter,
                    reasons,
                },
            ));
        }
        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        picks = scored.into_iter().take(4).map(|(_, p)| p).collect();
    }

    // 5) Matchup & Auto-Runes dès que mon champion est connu (verrouillé ou en finalisation)
    let mut matchup_wr = None;
    let mut matchup_style = None;
    let mut skill_max = None;
    let mut spells = Vec::new();
    let mut rune_status = None;
    let mut active_runes = None;

    if let Some(me_c) = my_champ {
        let m = opgg::matchup_cached(
            &me_c.name_en,
            &me_c.id,
            opp_champ.map(|o| o.name_en.as_str()),
            opp_champ.map(|o| o.id.as_str()),
            opp_champ.map(|o| o.key),
            &my_pos,
            "CLASSIC",
        );
        if let Some(md) = m {
            matchup_wr = md.wr.map(|w| (w * 100.0).round() as u32);
            matchup_style = md.style.clone();
            if !md.skill_max.is_empty() {
                skill_max = Some(md.skill_max.join(" > "));
            }
            spells = md.spells.iter().filter_map(|&id| spell_name(id).map(String::from)).collect();

            if let Some(rs) = &md.runes {
                active_runes = Some(rs.clone());
                let perks = rs.all_perks();
                let keystone = if !rs.keystone_name.is_empty() {
                    rs.keystone_name.clone()
                } else {
                    st.rune_name(perks[0]).unwrap_or_else(|| "Runes OP.GG".into())
                };
                let primary = if !rs.primary_name.is_empty() {
                    rs.primary_name.clone()
                } else {
                    st.style_name(rs.primary_page).unwrap_or_default()
                };
                let secondary = if !rs.secondary_name.is_empty() {
                    rs.secondary_name.clone()
                } else {
                    st.style_name(rs.secondary_page).unwrap_or_default()
                };

                // Import automatique dès que le champion est verrouillé (ou si bouton manuel cliqué)
                let should_auto = cs.my_locked || cs.phase_name == "FINALIZATION" || force_runes;
                let sig = format!(
                    "{}|{}|{}|{:?}",
                    me_c.key,
                    opp_champ.map(|o| o.key).unwrap_or(0),
                    my_pos,
                    perks
                );
                if should_auto && (force_runes || *last_rune_sig != sig) {
                    if let Some(a) = auth {
                        let page_name = match opp_champ {
                            Some(o) => format!("WowIsland: {} vs {}", me_c.name_en, o.name_en),
                            None => format!("WowIsland: {} {}", me_c.name_en, role_label(&my_pos)),
                        };
                        match crate::lol::lcu::apply_rune_page(agent, a, &page_name, rs.primary_page, rs.secondary_page, &perks) {
                            Ok(()) => {
                                crate::log(&format!("coach LoL : runes appliquées auto — {page_name} ({keystone})"));
                                *last_rune_sig = sig;
                                *last_rune_result = Some((true, "Runes appliquées ✓".into()));
                            }
                            Err(e) => {
                                crate::log(&format!("coach LoL : runes auto échec ({e})"));
                                *last_rune_sig = sig;
                                *last_rune_result = Some((false, e));
                            }
                        }
                    }
                }
                let (applied, status) = match last_rune_result.as_ref() {
                    Some((ok, msg)) if should_auto => (*ok, msg.clone()),
                    _ => (false, "Verrouille pour appliquer auto".into()),
                };
                rune_status = Some(RuneStatus { keystone, primary, secondary, applied, status });
            }
        }
    }

    let turn = if cs.my_locked {
        "locked"
    } else if cs.is_my_pick_turn {
        "pick_turn"
    } else if cs.is_my_ban_turn {
        "ban_turn"
    } else {
        "waiting"
    }
    .to_string();

    let view = DraftView {
        turn,
        time_left: cs.time_left_s,
        my_locked: cs.my_locked,
        opp_uncertain: opp_champ.is_some() && !opp_confident,
        picks,
        comp_notes,
        runes: rune_status,
        skill_max,
        spells,
    };

    (
        view,
        my_champ.map(|c| c.name_en.clone()),
        my_champ.map(|c| st.champ_icon(&c.id)),
        opp_champ.map(|c| c.name_en.clone()),
        opp_champ.map(|c| st.champ_icon(&c.id)),
        role_label(&my_pos).to_string(),
        matchup_wr,
        matchup_style,
        active_runes,
    )
}
