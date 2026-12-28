//! Optimiseur d'Items In-Game Contextuel :
//! Analyse TON champion + les 5 ennemis en direct (dégâts AD/AP pondérés par qui est fed,
//! armure/RM réellement achetées par les ennemis, soigneurs, boucliers, CC durs, assassins fed)
//! et sélectionne :
//! - Les meilleures bottes parmi celles viables sur ton champion (OP.GG)
//! - La meilleure variante de core 3 items parmi les top builds OP.GG de ton champion
//! - Des 4e & 5e items situationnels adaptés (avec badge explicatif : Anti-heal, Anti-AP, Anti-tanks…)
//! - L'or manquant exact + le prochain composant clé achetable maintenant.

use crate::lol::draft::{is_ad, is_ap, is_tank_engage};
use crate::lol::opgg::MatchupData;
use crate::lol::{Champ, Item, Static};
use serde_json::Value;
use std::collections::HashSet;

/// Gros soigneurs (identifiants Data Dragon) : justifient un item anti-heal.
pub const HEALERS: &[&str] = &[
    "Aatrox", "Soraka", "Yuumi", "Vladimir", "Sylas", "DrMundo", "Warwick", "Swain", "Briar", "Illaoi",
    "Fiddlesticks", "Nami", "Sona", "Seraphine", "Senna", "Zac", "Volibear", "Trundle", "Olaf", "Gwen",
    "Viego", "Belveth", "Nasus", "Renata", "Milio", "Kayn", "Elise", "Maokai", "Udyr", "Irelia", "Samira",
    "Yone", "Hecarim", "Nilah", "Mordekaiser", "RedKayn", "Sion",
];

pub const SHIELDERS: &[&str] = &[
    "Lulu", "Karma", "Janna", "TahmKench", "Sett", "Shen", "Mordekaiser", "Ivern", "Seraphine", "Lux",
    "Orianna", "Viktor", "Riven", "Yasuo", "Yone", "Ambessa", "Nautilus", "Skarner", "Sona", "Milio", "Morgana",
];

pub const HARD_CC: &[&str] = &[
    "Malzahar", "Skarner", "Warwick", "Mordekaiser", "Leona", "Nautilus", "Lissandra", "Morgana", "Sejuani",
    "Amumu", "TwistedFate", "Veigar", "Ashe", "Annie", "Thresh", "Alistar", "Rell", "Maokai", "Vex", "Renata",
    "Neeko", "Fiddlesticks", "Syndra", "Elise", "Pantheon", "Vi", "Rammus", "Galio", "Braum", "Zac", "Lux",
    "Ahri", "Seraphine", "Swain", "Poppy", "Gragas", "Gnar", "Kennen", "Hwei", "Mel",
];

pub const SUPPRESSION_CC: &[&str] = &["Malzahar", "Skarner", "Warwick", "Mordekaiser"];

pub const ASSASSINS: &[&str] = &[
    "Zed", "Talon", "Rengar", "Khazix", "Fizz", "Leblanc", "Akali", "Evelynn", "Qiyana", "Kayn", "Naafiri",
    "Katarina", "Ekko", "Shaco", "Pyke", "Diana", "Nocturne", "BlueKayn", "Yone", "Kassadin",
];

// Familles d'items par rôle tactique (IDs Data Dragon)
const MR_ITEMS: &[u32] = &[3156, 3091, 3102, 4401, 2504, 3065, 8020, 6664, 3139, 3111, 3155, 3190];
const ARMOR_ITEMS: &[u32] = &[6333, 3026, 3157, 3110, 3143, 3075, 3068, 6662, 3742, 3047, 6665, 2502, 3190];
const ANTI_TANK_ITEMS: &[u32] = &[3071, 3036, 3033, 6694, 3302, 3135, 3137, 6653, 3153, 6631, 4633, 3124, 3091];
const ANTI_HEAL_ITEMS: &[u32] = &[3075, 3165, 3033, 6609, 3123, 3916, 3076];
const ANTI_SHIELD_ITEMS: &[u32] = &[6695, 4645];
const ANTI_BURST_ITEMS: &[u32] = &[3157, 3026, 3053, 6333, 6673, 3102, 3814, 3156];

#[derive(Clone, Debug, Default)]
pub struct EnemyAnalysis {
    pub ad_pct: u32,
    pub ap_pct: u32,
    pub ad_count: usize,
    pub ap_count: usize,
    pub healers: Vec<String>,
    pub shielders: usize,
    pub hard_cc: usize,
    pub suppression: Option<String>,
    pub tanks: usize,
    pub armor_stackers: usize,
    pub mr_stackers: usize,
    /// (Nom champion, kills, deaths, is_ap, is_assassin)
    pub fed_threats: Vec<(String, i64, i64, bool, bool)>,
}

fn champ_id_val(p: &Value) -> String {
    p["rawChampionName"].as_str().and_then(|s| s.rsplit('_').next()).unwrap_or("").to_string()
}

fn num(v: &Value) -> i64 {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).unwrap_or(0)
}

pub fn analyze_enemies(enemies: &[&Value], my_lvl: i64, st: &Static) -> EnemyAnalysis {
    let mut a = EnemyAnalysis::default();
    let mut ad_weight = 0.0f64;
    let mut ap_weight = 0.0f64;

    for e in enemies {
        let cid = champ_id_val(e);
        let cname = e["championName"].as_str().unwrap_or(&cid).to_string();
        let k = num(&e["scores"]["kills"]);
        let d = num(&e["scores"]["deaths"]);
        let elvl = num(&e["level"]);
        // Pondération par menace réelle (un ennemi 7/1 compte beaucoup plus qu'un 0/5)
        let threat = (1.0 + (k - d).max(0) as f64 * 0.28 + if elvl >= my_lvl + 2 { 0.35 } else { 0.0 }).min(3.0);

        let ch = st.champs.get(&cid);
        let enemy_is_ap = ch.map(is_ap).unwrap_or(false);
        let enemy_is_ad = ch.map(is_ad).unwrap_or(true);
        if enemy_is_ap && !enemy_is_ad {
            a.ap_count += 1;
            ap_weight += threat;
        } else if enemy_is_ad && !enemy_is_ap {
            a.ad_count += 1;
            ad_weight += threat;
        } else {
            // Hybride
            a.ad_count += 1;
            a.ap_count += 1;
            ad_weight += threat * 0.55;
            ap_weight += threat * 0.55;
        }

        if ch.map(is_tank_engage).unwrap_or(false) {
            a.tanks += 1;
        }
        if HEALERS.contains(&cid.as_str()) {
            a.healers.push(cname.clone());
        }
        if SHIELDERS.contains(&cid.as_str()) {
            a.shielders += 1;
        }
        if HARD_CC.contains(&cid.as_str()) {
            a.hard_cc += 1;
        }
        if SUPPRESSION_CC.contains(&cid.as_str()) && a.suppression.is_none() {
            a.suppression = Some(cname.clone());
        }
        if k >= 4 && k >= d + 2 {
            a.fed_threats.push((cname.clone(), k, d, enemy_is_ap && !enemy_is_ad, ASSASSINS.contains(&cid.as_str())));
        }

        // Analyse des VRAIS items achetés par cet ennemi (armure, RM, soin, bouclier)
        let mut e_armor = 0.0;
        let mut e_mr = 0.0;
        let mut e_heal_item = false;
        let mut e_shield_item = false;
        if let Some(arr) = e["items"].as_array() {
            for it in arr {
                let id = it["itemID"].as_u64().unwrap_or(0) as u32;
                if let Some(meta) = st.items.get(&id) {
                    e_armor += meta.armor;
                    e_mr += meta.mr;
                }
                if matches!(id, 3072 | 3153 | 6610 | 3065 | 6617 | 3074) {
                    e_heal_item = true;
                }
                if matches!(id, 3053 | 6673 | 3190 | 3040) {
                    e_shield_item = true;
                }
            }
        }
        if e_armor >= 65.0 {
            a.armor_stackers += 1;
        }
        if e_mr >= 65.0 {
            a.mr_stackers += 1;
        }
        if e_heal_item && !a.healers.contains(&cname) && k >= 3 {
            a.healers.push(cname.clone());
        }
        if e_shield_item {
            a.shielders += 1;
        }
    }

    let tot = (ad_weight + ap_weight).max(0.001);
    a.ad_pct = ((ad_weight / tot) * 100.0).round() as u32;
    a.ap_pct = 100u32.saturating_sub(a.ad_pct);
    a.fed_threats.sort_by(|x, y| (y.1 - y.2).cmp(&(x.1 - x.2)));
    a
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MyClass {
    Tank,
    MageAp,
    Marksman,
    AdAssassin,
    AdBruiser,
    Enchanter,
}

fn classify_me(ch: Option<&Champ>, pos: &str) -> MyClass {
    let Some(c) = ch else { return MyClass::AdBruiser };
    if pos == "UTILITY" && c.tags.iter().any(|t| t == "Support") && !is_tank_engage(c) {
        return MyClass::Enchanter;
    }
    if c.tags.first().map(|t| t == "Tank").unwrap_or(false) {
        return MyClass::Tank;
    }
    if is_ap(c) && !is_ad(c) {
        return MyClass::MageAp;
    }
    if c.tags.first().map(|t| t == "Marksman").unwrap_or(false) || pos == "BOTTOM" {
        return MyClass::Marksman;
    }
    if c.tags.first().map(|t| t == "Assassin").unwrap_or(false) || ASSASSINS.contains(&c.id.as_str()) {
        return MyClass::AdAssassin;
    }
    MyClass::AdBruiser
}

fn item_situation_bonus(id: u32, e: &EnemyAnalysis, st: &Static) -> (f64, Option<String>) {
    let mut bonus = 0.0f64;
    let mut reason: Option<String> = None;

    let fed_ap = e.fed_threats.iter().find(|t| t.3);
    let fed_ad = e.fed_threats.iter().find(|t| !t.3);
    let fed_ass = e.fed_threats.iter().find(|t| t.4);

    let meta = st.items.get(&id);
    let is_mr = MR_ITEMS.contains(&id) || meta.map(|m| m.mr >= 35.0).unwrap_or(false);
    let is_armor = ARMOR_ITEMS.contains(&id) || meta.map(|m| m.armor >= 35.0).unwrap_or(false);

    if is_mr {
        if e.ap_pct >= 62 || fed_ap.is_some() {
            bonus += 16.0;
            reason = Some(if let Some(f) = fed_ap {
                format!("Anti-AP ({} {}/{})", f.0, f.1, f.2)
            } else {
                format!("Anti-AP ({}% AP)", e.ap_pct)
            });
        } else if e.ap_pct <= 22 {
            bonus -= 18.0; // inutile d'acheter de la RM contre 0-1 AP faible !
        }
    }
    if is_armor {
        if e.ad_pct >= 68 || fed_ad.is_some() {
            bonus += 15.0;
            if reason.is_none() {
                reason = Some(if let Some(f) = fed_ad {
                    format!("Anti-AD ({} {}/{})", f.0, f.1, f.2)
                } else {
                    format!("Anti-AD ({}% AD)", e.ad_pct)
                });
            }
        } else if e.ad_pct <= 24 {
            bonus -= 16.0;
        }
    }
    if ANTI_HEAL_ITEMS.contains(&id) {
        if e.healers.len() >= 2 {
            bonus += 22.0;
            reason = Some(format!("Anti-heal ({})", e.healers.iter().take(2).cloned().collect::<Vec<_>>().join("+")));
        } else if e.healers.len() == 1 {
            bonus += 6.0;
        } else {
            bonus -= 14.0;
        }
    }
    if ANTI_TANK_ITEMS.contains(&id) {
        if e.tanks >= 2 || e.armor_stackers >= 2 || e.mr_stackers >= 2 {
            bonus += 18.0;
            if reason.is_none() {
                reason = Some("Anti-tanks / %Pén".into());
            }
        }
    }
    if ANTI_SHIELD_ITEMS.contains(&id) && e.shielders >= 2 {
        bonus += 16.0;
        reason = Some(format!("Anti-boucliers ({})", e.shielders));
    }
    if ANTI_BURST_ITEMS.contains(&id) && fed_ass.is_some() {
        bonus += 12.0;
        if reason.is_none() {
            let f = fed_ass.unwrap();
            reason = Some(format!("Survie vs {} {}/{}", f.0, f.1, f.2));
        }
    }
    if id == 3139 && e.suppression.is_some() {
        bonus += 20.0;
        reason = Some(format!("QSS vs {}", e.suppression.as_deref().unwrap_or("CC")));
    }
    (bonus, reason)
}

pub struct BuildPlan {
    pub items: Vec<Item>,
    pub next: Option<Item>,
    pub missing: Option<i64>,
    pub buyable_comp: Option<String>,
    pub adapt_tip: Option<String>,
}

/// Construit le build complet 5-6 items le plus optimal pour TON champion contre CETTE équipe adverse.
pub fn compute_build(
    me_champ: Option<&Champ>,
    pos: &str,
    m: &MatchupData,
    owned: &[u32],
    gold: i64,
    enemies: &EnemyAnalysis,
    st: &Static,
) -> BuildPlan {
    let owned_set: HashSet<u32> = owned.iter().copied().collect();
    let has_boots = owned.iter().any(|i| st.items.get(i).map(|x| x.boots && x.total > 300).unwrap_or(false));
    let class = classify_me(me_champ, pos);

    // 1) Meilleures bottes (score OP.GG + adaptation AD/AP/CC)
    let mut boot_id: Option<u32> = m.boots.first().and_then(|b| b.ids.first().copied());
    let mut boot_reason: Option<String> = None;
    let can_def_boots = !matches!(class, MyClass::Enchanter);

    if !m.boots.is_empty() {
        let mut best_b = (f64::NEG_INFINITY, boot_id.unwrap_or(0), None::<String>);
        let mut boot_cands: Vec<(u32, f64)> = m
            .boots
            .iter()
            .filter_map(|b| {
                let id = *b.ids.first()?;
                let base = b.wr() * 35.0 + (b.play.max(1) as f64).ln() * 2.5;
                Some((id, base))
            })
            .collect();
        // Si menace extrême AD ou CC/AP, permet aussi Steelcaps / Mercs même si peu pickés
        if can_def_boots && (enemies.ad_pct >= 72 || enemies.ad_count >= 4) && !boot_cands.iter().any(|(i, _)| *i == 3047) {
            boot_cands.push((3047, 18.0));
        }
        if can_def_boots && (enemies.hard_cc >= 3 || enemies.ap_pct >= 66) && !boot_cands.iter().any(|(i, _)| *i == 3111) {
            boot_cands.push((3111, 18.0));
        }

        for (id, base) in boot_cands {
            let mut sc = base;
            let mut rsn = None;
            if id == 3047 {
                if enemies.ad_pct >= 68 || enemies.ad_count >= 4 {
                    sc += 18.0;
                    rsn = Some(format!("{}% AD", enemies.ad_pct));
                } else if enemies.ad_pct <= 28 {
                    sc -= 16.0;
                }
            } else if id == 3111 {
                if enemies.hard_cc >= 3 {
                    sc += 18.0;
                    rsn = Some(format!("{} CC durs", enemies.hard_cc));
                } else if enemies.ap_pct >= 64 {
                    sc += 16.0;
                    rsn = Some(format!("{}% AP", enemies.ap_pct));
                } else if enemies.ap_pct <= 24 && enemies.hard_cc <= 1 {
                    sc -= 14.0;
                }
            }
            if sc > best_b.0 {
                best_b = (sc, id, rsn);
            }
        }
        if best_b.1 > 0 {
            boot_id = Some(best_b.1);
            boot_reason = best_b.2;
        }
    }

    // 2) Meilleur core 3 items parmi les variantes OP.GG du champion
    let mut chosen_core: Vec<u32> = Vec::new();
    let mut reasons_map: std::collections::HashMap<u32, String> = std::collections::HashMap::new();
    if !m.cores.is_empty() {
        let mut best_c = (f64::NEG_INFINITY, 0usize);
        for (idx, var) in m.cores.iter().enumerate() {
            let mut sc = var.wr() * 45.0 + (var.play.max(1) as f64).ln() * 2.8;
            // Préfère légèrement le core qui contient déjà des items que le joueur a achetés !
            let overlap = var.ids.iter().filter(|id| owned_set.contains(id)).count();
            sc += overlap as f64 * 14.0;
            for &id in &var.ids {
                let (b, rsn) = item_situation_bonus(id, enemies, st);
                sc += b * 0.7;
                if let Some(r) = rsn {
                    reasons_map.entry(id).or_insert(r);
                }
            }
            if sc > best_c.0 {
                best_c = (sc, idx);
            }
        }
        chosen_core = m.cores[best_c.1].ids.clone();
    }

    // 3) Construction du build final 5-6 slots : 1er core → Bottes → 2e & 3e core → 4e & 5e situationnels
    let mut order: Vec<u32> = Vec::new();
    let push_unique = |id: u32, list: &mut Vec<u32>| {
        if id > 0 && st.items.contains_key(&id) && !list.contains(&id) {
            list.push(id);
        }
    };
    if let Some(&first) = chosen_core.first() {
        push_unique(first, &mut order);
    }
    if let Some(b) = boot_id {
        if let Some(r) = boot_reason {
            reasons_map.insert(b, r);
        }
        push_unique(b, &mut order);
    }
    for &id in chosen_core.iter().skip(1) {
        push_unique(id, &mut order);
    }

    // 4) Items 4 & 5 : sélection contextuelle dans fourth_items + last_items + injections anti-comp manquantes
    let mut pool: Vec<(u32, f64, Option<String>)> = Vec::new();
    for var in m.fourth_items.iter().chain(m.last_items.iter()) {
        for &id in &var.ids {
            if order.contains(&id) || !st.items.contains_key(&id) || st.items[&id].boots {
                continue;
            }
            if pool.iter().any(|(x, _, _)| *x == id) {
                continue;
            }
            let base = var.wr() * 32.0 + (var.play.max(1) as f64).ln() * 2.0;
            let (bonus, rsn) = item_situation_bonus(id, enemies, st);
            pool.push((id, base + bonus, rsn));
        }
    }

    // Injections situationnelles garanties selon la classe du joueur si l'équipe adverse l'exige vraiment
    let mut inject = |id: u32, score: f64, rsn: String| {
        if !order.contains(&id) && st.items.contains_key(&id) {
            if let Some(e) = pool.iter_mut().find(|(x, _, _)| *x == id) {
                e.1 = e.1.max(score);
                e.2 = Some(rsn);
            } else {
                pool.push((id, score, Some(rsn)));
            }
        }
    };

    let has_anti_heal = order.iter().any(|i| ANTI_HEAL_ITEMS.contains(i)) || owned.iter().any(|i| ANTI_HEAL_ITEMS.contains(i));
    if enemies.healers.len() >= 2 && !has_anti_heal {
        let ah = match class {
            MyClass::Tank => 3075,       // Cotte épineuse
            MyClass::MageAp => 3165,     // Morellonomicon
            MyClass::Marksman => 3033,   // Rappel mortel
            MyClass::Enchanter => 3165,
            _ => 6609,                   // Épée dentelée chimico-punk
        };
        inject(ah, 52.0, format!("Anti-heal ({})", enemies.healers.iter().take(2).cloned().collect::<Vec<_>>().join("+")));
    }

    let has_pen = order.iter().any(|i| ANTI_TANK_ITEMS.contains(i));
    if (enemies.tanks >= 2 || enemies.armor_stackers >= 2 || enemies.mr_stackers >= 2) && !has_pen {
        let pen = match class {
            MyClass::MageAp => if enemies.mr_stackers >= 1 { 3135 } else { 3137 }, // Bâton du vide / Cryptbloom
            MyClass::Marksman => 3036,                                             // Salutations de Dominik
            MyClass::AdAssassin => 6694,                                           // Rancune de Serylda
            MyClass::AdBruiser => 3071,                                            // Couperet noir
            _ => 0,
        };
        if pen > 0 {
            inject(pen, 50.0, "Anti-tanks / %Pén".into());
        }
    }

    if enemies.shielders >= 2 && class == MyClass::AdAssassin {
        inject(6695, 49.0, format!("Anti-boucliers ({})", enemies.shielders));
    }

    if let Some(sup) = &enemies.suppression {
        if matches!(class, MyClass::Marksman | MyClass::AdBruiser) {
            inject(3139, 48.0, format!("QSS vs {sup}"));
        }
    }

    if let Some(f) = enemies.fed_threats.first() {
        let (fnm, fk, fd, is_f_ap, is_f_ass) = f;
        if *is_f_ap && !order.iter().any(|i| MR_ITEMS.contains(i)) {
            let def = match class {
                MyClass::MageAp => 3102,                      // Voile de la banshee
                MyClass::Tank => 2504,                        // Rookern kaénique
                MyClass::AdBruiser | MyClass::AdAssassin | MyClass::Marksman => 3156, // Gueule de Malmortius
                MyClass::Enchanter => 3190,
            };
            inject(def, 47.0, format!("Anti-AP ({fnm} {fk}/{fd})"));
        } else if (*is_f_ass || !*is_f_ap) && !order.iter().any(|i| ARMOR_ITEMS.contains(i)) {
            let def = match class {
                MyClass::MageAp => 3157,                      // Sablier de Zhonya
                MyClass::Tank => 3110,                        // Cœur gelé
                MyClass::Marksman => 3026,                    // Ange gardien
                MyClass::AdBruiser | MyClass::AdAssassin => 6333, // Danse de la mort
                MyClass::Enchanter => 3190,
            };
            inject(def, 46.0, format!("Survie vs {fnm} {fk}/{fd}"));
        }
    }

    pool.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    for (id, _, rsn) in pool {
        if order.len() >= 5 {
            break;
        }
        if let Some(r) = rsn {
            reasons_map.insert(id, r);
        }
        push_unique(id, &mut order);
    }

    let items: Vec<Item> = order
        .iter()
        .filter_map(|&id| {
            let is_own = owned_set.contains(&id) || (Some(id) == boot_id && has_boots);
            let mut it = st.item(id, is_own)?;
            it.reason = reasons_map.get(&id).cloned();
            Some(it)
        })
        .collect();

    // 5) Prochain item + or manquant + meilleur composant achetable maintenant
    let mut next = None;
    let mut missing = None;
    let mut buyable_comp = None;
    if let Some(n) = items.iter().find(|i| !i.owned) {
        let left = st.cost_left(n.id, &mut owned.to_vec());
        let miss = (left - gold).max(0);
        missing = Some(miss);
        next = Some(n.clone());
        if miss > 0 && gold >= 700 {
            if let Some(data) = st.items.get(&n.id) {
                let mut best_c: Option<(i64, String)> = None;
                for &cid in &data.from {
                    if !owned_set.contains(&cid) {
                        let cleft = st.cost_left(cid, &mut owned.to_vec());
                        if cleft > 0 && cleft <= gold {
                            if let Some(cm) = st.items.get(&cid) {
                                if best_c.as_ref().map(|(g, _)| cleft > *g).unwrap_or(true) {
                                    best_c = Some((cleft, cm.name.clone()));
                                }
                            }
                        }
                    }
                }
                buyable_comp = best_c.map(|(_, nm)| nm);
            }
        }
    }

    // Conseil d'adaptation résumé (si le prochain item ou un item clé du build a une raison situationnelle)
    let adapt_tip = items
        .iter()
        .find(|i| !i.owned && i.reason.is_some())
        .map(|i| format!("{} ({})", i.name, i.reason.as_deref().unwrap_or("")));

    BuildPlan { items, next, missing, buyable_comp, adapt_tip }
}
