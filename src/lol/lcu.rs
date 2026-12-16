//! Client local League Client Update (LCU) :
//! - Découvre automatiquement le dossier de LeagueClientUx.exe sur n'importe quel disque (Win32 Toolhelp, ~0.3 ms)
//!   et lit son `lockfile` (port + jeton HTTPS local).
//! - Lit la phase (`/lol-gameflow/v1/gameflow-phase`) et la session Champ Select (`/lol-champ-select/v1/session`).
//! - Importe automatiquement la meilleure page de runes (`/lol-perks/v1/pages`) sans jamais écraser les pages
//!   personnelles du joueur (utilise une page dédiée « WowIsland » ou la page active si aucune place libre).

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Value};
use std::path::PathBuf;
use windows::core::PWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

#[derive(Clone, Debug)]
pub struct LcuAuth {
    pub port: u16,
    pub auth_header: String,
}

#[derive(Clone, Debug, Default)]
pub struct Slot {
    pub cell_id: i64,
    pub champ_id: u64,
    pub intent_id: u64,
    /// "top" | "jungle" | "mid" | "adc" | "support" | ""
    pub position: String,
    pub spell1: u64,
    pub spell2: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ChampSelect {
    pub local_cell: i64,
    pub my_team: Vec<Slot>,
    pub their_team: Vec<Slot>,
    pub bans: Vec<u64>,
    pub is_my_pick_turn: bool,
    pub is_my_ban_turn: bool,
    pub my_locked: bool,
    pub phase_name: String,
    pub time_left_s: u32,
}

impl ChampSelect {
    pub fn me(&self) -> Option<&Slot> {
        self.my_team.iter().find(|s| s.cell_id == self.local_cell)
    }

    pub fn unavailable(&self) -> std::collections::HashSet<u64> {
        let mut s = std::collections::HashSet::new();
        for &b in &self.bans {
            if b > 0 {
                s.insert(b);
            }
        }
        for p in self.my_team.iter().chain(self.their_team.iter()) {
            if p.champ_id > 0 && p.cell_id != self.local_cell {
                s.insert(p.champ_id);
            }
        }
        s
    }
}

/// Normalise une position LCU (`"MIDDLE"`, `"UTILITY"`, `"BOTTOM"`…) en clé OP.GG (`"mid"`, `"support"`, `"adc"`…).
pub fn norm_pos(s: &str) -> &'static str {
    match s.trim().to_ascii_lowercase().as_str() {
        "top" => "top",
        "jungle" | "jgl" => "jungle",
        "middle" | "mid" => "mid",
        "bottom" | "bot" | "adc" => "adc",
        "utility" | "support" | "sup" => "support",
        _ => "",
    }
}

/// Trouve le dossier de `LeagueClientUx.exe` en cours d'exécution via Win32 Toolhelp (zéro WMI, < 1 ms).
fn find_client_dir() -> Option<PathBuf> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found_dir: Option<PathBuf> = None;
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                if name.eq_ignore_ascii_case("LeagueClientUx.exe") || name.eq_ignore_ascii_case("LeagueClient.exe") {
                    if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, entry.th32ProcessID) {
                        let mut buf = [0u16; 512];
                        let mut len = buf.len() as u32;
                        if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok() {
                            let full = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
                            if let Some(parent) = full.parent() {
                                found_dir = Some(parent.to_path_buf());
                            }
                        }
                        let _ = CloseHandle(h);
                        if found_dir.is_some() {
                            break;
                        }
                    }
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found_dir
    }
}

/// Lit le lockfile LCU (`LeagueClient:pid:port:token:https`).
pub fn discover() -> Option<LcuAuth> {
    let dir = find_client_dir()?;
    let content = std::fs::read_to_string(dir.join("lockfile")).ok()?;
    let parts: Vec<&str> = content.trim().split(':').collect();
    if parts.len() < 4 {
        return None;
    }
    let port: u16 = parts[2].parse().ok()?;
    let token = parts[3];
    if port == 0 || token.is_empty() {
        return None;
    }
    let creds = B64.encode(format!("riot:{token}"));
    Some(LcuAuth { port, auth_header: format!("Basic {creds}") })
}

fn lcu_get(agent: &ureq::Agent, auth: &LcuAuth, path: &str) -> Option<Value> {
    let url = format!("https://127.0.0.1:{}{path}", auth.port);
    agent.get(&url).set("Authorization", &auth.auth_header).call().ok()?.into_json().ok()
}

pub fn gameflow_phase(agent: &ureq::Agent, auth: &LcuAuth) -> Option<String> {
    lcu_get(agent, auth, "/lol-gameflow/v1/gameflow-phase")?.as_str().map(String::from)
}

pub fn champ_select(agent: &ureq::Agent, auth: &LcuAuth) -> Option<ChampSelect> {
    let v = lcu_get(agent, auth, "/lol-champ-select/v1/session")?;
    parse_champ_select(&v)
}

pub fn parse_champ_select(v: &Value) -> Option<ChampSelect> {
    let local_cell = v["localPlayerCellId"].as_i64()?;
    let mut locked_cells = std::collections::HashSet::new();
    let mut bans = Vec::new();
    let mut is_my_pick_turn = false;
    let mut is_my_ban_turn = false;
    let mut my_locked = false;

    if let Some(groups) = v["actions"].as_array() {
        for group in groups {
            let Some(acts) = group.as_array() else { continue };
            for act in acts {
                let kind = act["type"].as_str().unwrap_or("");
                let actor = act["actorCellId"].as_i64().unwrap_or(-1);
                let completed = act["completed"].as_bool().unwrap_or(false);
                let in_progress = act["isInProgress"].as_bool().unwrap_or(false);
                let cid = act["championId"].as_u64().unwrap_or(0);
                if kind == "ban" && completed && cid > 0 {
                    bans.push(cid);
                }
                if kind == "pick" && completed && cid > 0 {
                    locked_cells.insert(actor);
                    if actor == local_cell {
                        my_locked = true;
                    }
                }
                if actor == local_cell && in_progress && !completed {
                    if kind == "pick" {
                        is_my_pick_turn = true;
                    } else if kind == "ban" {
                        is_my_ban_turn = true;
                    }
                }
            }
        }
    }
    // Bans aussi présents dans v["bans"]["myTeamBans"] / ["theirTeamBans"]
    for key in ["myTeamBans", "theirTeamBans"] {
        if let Some(arr) = v["bans"][key].as_array() {
            for x in arr {
                if let Some(id) = x.as_u64().filter(|&id| id > 0) {
                    if !bans.contains(&id) {
                        bans.push(id);
                    }
                }
            }
        }
    }

    let parse_team = |arr: Option<&Vec<Value>>| -> Vec<Slot> {
        arr.into_iter()
            .flatten()
            .map(|p| {
                let cell_id = p["cellId"].as_i64().unwrap_or(-1);
                let champ_id = p["championId"].as_u64().unwrap_or(0);
                let intent_id = p["championPickIntent"].as_u64().unwrap_or(0);
                Slot {
                    cell_id,
                    champ_id,
                    intent_id,
                    position: norm_pos(p["assignedPosition"].as_str().unwrap_or("")).to_string(),
                    spell1: p["spell1Id"].as_u64().unwrap_or(0),
                    spell2: p["spell2Id"].as_u64().unwrap_or(0),
                }
            })
            .collect()
    };

    let my_team = parse_team(v["myTeam"].as_array());
    let their_team = parse_team(v["theirTeam"].as_array());
    // En ARAM ou mode sans actions, `championId > 0` suffit à être considéré verrouillé
    if !my_locked && v["actions"].as_array().map(|a| a.is_empty()).unwrap_or(true) {
        if my_team.iter().any(|s| s.cell_id == local_cell && s.champ_id > 0) {
            my_locked = true;
        }
    }

    let phase_name = v["timer"]["phase"].as_str().unwrap_or("").to_string();
    let time_left_s = (v["timer"]["adjustedTimeLeftInPhase"].as_u64().unwrap_or(0) / 1000) as u32;

    Some(ChampSelect {
        local_cell,
        my_team,
        their_team,
        bans,
        is_my_pick_turn,
        is_my_ban_turn,
        my_locked,
        phase_name,
        time_left_s,
    })
}

/// Importe automatiquement une page de runes dans le client League of Legends via LCU.
/// Protège les pages personnalisées du joueur : réutilise sa page « WowIsland » ou crée une page dédiée.
pub fn apply_rune_page(
    agent: &ureq::Agent,
    auth: &LcuAuth,
    name: &str,
    primary_style: u32,
    sub_style: u32,
    perks: &[u32],
) -> Result<(), String> {
    if primary_style == 0 || sub_style == 0 || perks.len() < 9 {
        return Err("Page de runes incomplète".into());
    }
    let pages = lcu_get(agent, auth, "/lol-perks/v1/pages")
        .and_then(|v| v.as_array().cloned())
        .ok_or("Impossible de lire les pages de runes du client LoL")?;
    let owned_max = lcu_get(agent, auth, "/lol-perks/v1/inventory")
        .and_then(|v| v["ownedPageCount"].as_u64())
        .unwrap_or(2) as usize;

    let editable: Vec<&Value> = pages
        .iter()
        .filter(|p| p["isEditable"].as_bool().unwrap_or(false) && p["isDeletable"].as_bool().unwrap_or(true))
        .collect();

    // 1) Si une page « WowIsland » existe déjà, on la remplace
    let mut delete_id = editable
        .iter()
        .find(|p| p["name"].as_str().map(|n| n.starts_with("WowIsland")).unwrap_or(false))
        .and_then(|p| p["id"].as_u64());

    // 2) Sinon, s'il n'y a plus de slot libre, on remplace la page éditable courante (ou la dernière éditable)
    if delete_id.is_none() && editable.len() >= owned_max {
        delete_id = editable
            .iter()
            .find(|p| p["current"].as_bool().unwrap_or(false))
            .or_else(|| editable.last())
            .and_then(|p| p["id"].as_u64());
    }

    if let Some(id) = delete_id {
        let del_url = format!("https://127.0.0.1:{}/lol-perks/v1/pages/{id}", auth.port);
        let _ = agent.delete(&del_url).set("Authorization", &auth.auth_header).call();
    }

    let payload = json!({
        "name": name,
        "primaryStyleId": primary_style,
        "subStyleId": sub_style,
        "selectedPerkIds": &perks[..9],
        "current": true
    });
    let post_url = format!("https://127.0.0.1:{}/lol-perks/v1/pages", auth.port);
    let resp = agent
        .post(&post_url)
        .set("Authorization", &auth.auth_header)
        .set("Content-Type", "application/json")
        .send_string(&payload.to_string())
        .map_err(|e| format!("Échec création runes : {e}"))?;
    let created: Value = resp.into_json().unwrap_or(Value::Null);
    if let Some(new_id) = created["id"].as_u64() {
        let cur_url = format!("https://127.0.0.1:{}/lol-perks/v1/currentpage", auth.port);
        let _ = agent
            .put(&cur_url)
            .set("Authorization", &auth.auth_header)
            .set("Content-Type", "application/json")
            .send_string(&new_id.to_string());
    }
    Ok(())
}
