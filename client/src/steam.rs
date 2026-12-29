//! 100% Steam-only discovery:
//!   - Steam install root & multi-disk libraryfolders.vdf parser
//!   - Installed Steam AppID scanner with `LastUpdated` timestamp (newest-installed first)
//!   - L1 local Steam 2:3 vertical cover cache resolver (0 network)
//!   - Installed trainer status & archived usage guide reader (`.titan_backup/<appid>/`)

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::win_api::{decode_text_auto, reg_read_string, HKCU, HKLM};

#[derive(Debug, Clone, Serialize)]
pub struct SteamInstalledGame {
    pub appid: String,
    pub name: String,
    pub game_root: String,
    pub library_path: String,
    pub last_updated: u64,
    pub last_played: u64,
    pub deployed_at: u64,
    pub deployed_version: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BackupManifest {
    #[serde(default)]
    pub appid: i32,
    #[serde(default)]
    pub patch_name: String,
    #[serde(default)]
    pub backup_time: String,
    #[serde(default)]
    pub backed_files: Vec<String>,
    #[serde(default)]
    pub created_files: Vec<String>,
    #[serde(default, rename = "type")]
    pub item_type: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub hotkey: String,
    #[serde(default)]
    pub launch_mode: String,
    #[serde(default)]
    pub launch_exe: String,
    #[serde(default)]
    pub launch_instructions: String,
    #[serde(default)]
    pub has_readme: bool,
}

pub fn get_steam_install_path(override_path: &str) -> Option<PathBuf> {
    let trimmed = override_path.trim();
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        if p.is_dir() {
            return Some(p);
        }
    }
    if let Some(val) = reg_read_string(HKCU, r"Software\Valve\Steam", "SteamPath") {
        let p = PathBuf::from(val.replace('/', "\\"));
        if p.is_dir() {
            return Some(p);
        }
    }
    if let Some(val) = reg_read_string(HKLM, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath") {
        let p = PathBuf::from(val.replace('/', "\\"));
        if p.is_dir() {
            return Some(p);
        }
    }
    for cand in [
        r"C:\Program Files (x86)\Steam",
        r"D:\steam",
        r"D:\Steam",
        r"E:\Steam",
    ] {
        let p = PathBuf::from(cand);
        if p.is_dir() {
            return Some(p);
        }
    }
    None
}

pub fn extract_vdf_kv(line: &str, key: &str) -> Option<String> {
    let mut parts = Vec::new();
    let mut in_quote = false;
    let mut cur = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quote {
                parts.push(std::mem::take(&mut cur));
                in_quote = false;
            } else {
                in_quote = true;
            }
        } else if in_quote {
            if c == '\\' {
                if let Some(&next_c) = chars.peek() {
                    if next_c == '"' || next_c == '\\' {
                        cur.push(c);
                        cur.push(chars.next().unwrap());
                        continue;
                    }
                }
            }
            cur.push(c);
        }
    }
    if parts.len() >= 2 && parts[0].eq_ignore_ascii_case(key) {
        Some(parts[1].clone())
    } else {
        None
    }
}

pub fn get_all_steam_libraries(steam_path: &Path) -> Vec<PathBuf> {
    let mut libs = vec![steam_path.to_path_buf()];
    let vdf_path = steam_path.join("steamapps").join("libraryfolders.vdf");
    let Ok(content) = fs::read_to_string(&vdf_path) else {
        return libs;
    };
    for line in content.lines() {
        if let Some(val) = extract_vdf_kv(line, "path") {
            let cleaned = val.replace("\\\\", "\\").replace('/', "\\");
            let pb = PathBuf::from(&cleaned);
            if pb.is_dir()
                && !libs
                    .iter()
                    .any(|e| e.to_string_lossy().eq_ignore_ascii_case(&pb.to_string_lossy()))
            {
                libs.push(pb);
            }
        }
    }
    libs
}

fn parse_app_manifest(acf_path: &Path) -> (String, String, u64, u64) {
    let Ok(content) = fs::read_to_string(acf_path) else {
        return (String::new(), String::new(), 0, 0);
    };
    let mut install_dir = String::new();
    let mut name = String::new();
    let mut last_updated = 0u64;
    let mut last_played = 0u64;
    for line in content.lines() {
        if install_dir.is_empty() {
            if let Some(v) = extract_vdf_kv(line, "installdir") {
                install_dir = v;
            }
        }
        if name.is_empty() {
            if let Some(v) = extract_vdf_kv(line, "name") {
                name = v;
            }
        }
        if last_updated == 0 {
            if let Some(v) = extract_vdf_kv(line, "LastUpdated") {
                last_updated = v.trim().parse::<u64>().unwrap_or(0);
            }
        }
        if last_played == 0 {
            if let Some(v) = extract_vdf_kv(line, "LastPlayed") {
                last_played = v.trim().parse::<u64>().unwrap_or(0);
            }
        }
        if !install_dir.is_empty() && !name.is_empty() && last_updated > 0 && last_played > 0 {
            break;
        }
    }
    let ctime = acf_path
        .metadata()
        .and_then(|m| m.created())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mtime = acf_path
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Use the newest install/update timestamp available
    let effective_updated = last_updated.max(ctime).max(if last_updated == 0 { mtime } else { 0 });
    (install_dir, name, effective_updated, last_played)
}

/// Normalize version string for comparison (always returns "vX.Y" format).
pub fn normalize_display_version(raw: &str) -> String {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    if clean.is_empty() {
        "v1.0".to_string()
    } else {
        format!("v{}", clean)
    }
}

fn detect_deployed_info(game_root: &Path, appid: &str) -> (Option<String>, u64) {
    let manifest_path = game_root
        .join(".titan_backup")
        .join(appid)
        .join("manifest.json");
    if !manifest_path.is_file() {
        return (None, 0);
    }
    let Ok(text) = fs::read_to_string(&manifest_path) else {
        return (None, 0);
    };
    let Ok(m) = serde_json::from_str::<BackupManifest>(&text) else {
        return (None, 0);
    };
    if !m.created_files.is_empty() {
        let any_exists = m
            .created_files
            .iter()
            .any(|rel| game_root.join(rel).is_file());
        if !any_exists {
            return (None, 0);
        }
    }
    let ts_from_field = m.backup_time.trim().parse::<u64>().unwrap_or(0);
    let ts_from_file = manifest_path
        .metadata()
        .and_then(|md| md.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    (
        Some(normalize_display_version(&m.version)),
        ts_from_field.max(ts_from_file),
    )
}

/// Read archived usage guide for an installed trainer in the active UI language.
/// In EN mode, returns None when no English readme file exists so ui.rs synthesizes a clean EN guide.
pub fn read_installed_readme(game_root: &Path, appid: &str, is_en: bool) -> Option<String> {
    let backup_dir = game_root.join(".titan_backup").join(appid);
    let cands: [PathBuf; 2] = if is_en {
        [backup_dir.join("readme_en.txt"), game_root.join("README_EN.txt")]
    } else {
        [backup_dir.join("readme.txt"), game_root.join("使用说明.txt")]
    };
    for cand in cands {
        if cand.is_file() {
            if let Ok(bytes) = fs::read(&cand) {
                let txt = decode_text_auto(&bytes).trim().to_string();
                if !txt.is_empty() {
                    return Some(txt);
                }
            }
        }
    }
    if !is_en {
        let manifest_path = backup_dir.join("manifest.json");
        if let Ok(text) = fs::read_to_string(&manifest_path) {
            if let Ok(m) = serde_json::from_str::<BackupManifest>(&text) {
                if !m.launch_instructions.trim().is_empty() {
                    return Some(m.launch_instructions);
                }
            }
        }
    }
    None
}

/// Scan all installed Steam games across all Steam libraries.
pub fn scan_installed_steam_games(override_path: &str) -> HashMap<String, SteamInstalledGame> {
    let mut map = HashMap::new();
    let Some(steam_path) = get_steam_install_path(override_path) else {
        return map;
    };
    for lib in get_all_steam_libraries(&steam_path) {
        let steamapps = lib.join("steamapps");
        let Ok(entries) = fs::read_dir(&steamapps) else {
            continue;
        };
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().into_owned();
            let Some(rest) = fname.strip_prefix("appmanifest_") else {
                continue;
            };
            let Some(appid) = rest.strip_suffix(".acf") else {
                continue;
            };
            if appid.is_empty() || !appid.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let (install_dir, name, last_updated, last_played) = parse_app_manifest(&entry.path());
            if install_dir.is_empty() {
                continue;
            }
            let game_root = steamapps.join("common").join(&install_dir);
            if !game_root.is_dir() {
                continue;
            }
            let (deployed_version, deployed_at) = detect_deployed_info(&game_root, appid);
            map.insert(
                appid.to_string(),
                SteamInstalledGame {
                    appid: appid.to_string(),
                    name,
                    game_root: game_root.to_string_lossy().into_owned(),
                    library_path: lib.to_string_lossy().into_owned(),
                    last_updated,
                    last_played,
                    deployed_at,
                    deployed_version,
                },
            );
        }
    }
    map
}

/// L1 Cover Lookup: Find Steam's local 2:3 vertical cover (600x900) with zero network requests.
pub fn find_local_steam_vertical_cover(override_path: &str, appid: &str) -> Option<PathBuf> {
    let steam_path = get_steam_install_path(override_path)?;
    let libcache = steam_path.join("appcache").join("librarycache");
    if !libcache.is_dir() {
        return None;
    }

    for name in [
        format!("{}_library_600x900_schinese.jpg", appid),
        format!("{}_library_600x900.jpg", appid),
        format!("{}_library_capsule.jpg", appid),
    ] {
        let p = libcache.join(name);
        if p.is_file() {
            return Some(p);
        }
    }

    let app_dir = libcache.join(appid);
    if app_dir.is_dir() {
        for cand in [
            "library_600x900_schinese.jpg",
            "library_600x900.jpg",
            "library_capsule_schinese.jpg",
            "library_capsule.jpg",
        ] {
            let p = app_dir.join(cand);
            if p.is_file() {
                return Some(p);
            }
        }
        if let Ok(subs) = fs::read_dir(&app_dir) {
            for sub in subs.flatten() {
                let sp = sub.path();
                if !sp.is_dir() {
                    continue;
                }
                for cand in [
                    "library_600x900_schinese.jpg",
                    "library_600x900.jpg",
                    "library_capsule_schinese.jpg",
                    "library_capsule.jpg",
                ] {
                    let p = sp.join(cand);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}
