//! Local configuration & cache storage under %LOCALAPPDATA%\TweakCove.

use std::collections::hash_map::RandomState;
use std::collections::HashMap;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const APP_VERSION: &str = "1.0.2";
pub const DEFAULT_API_BASE: &str = "https://www.tweakcove.com";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_theme")]
    pub theme: String, // "dark" | "light"
    #[serde(default = "default_lang")]
    pub lang: String, // "auto" | "zh" | "en"
    #[serde(default)]
    pub steam_path_override: String,
    #[serde(default = "default_api_base")]
    pub api_base: String,
    #[serde(default)]
    pub client_id: String, // Random anonymous install ID (zero hardware info)
}

fn default_theme() -> String {
    "dark".to_string()
}

fn default_lang() -> String {
    "auto".to_string()
}

fn default_api_base() -> String {
    DEFAULT_API_BASE.to_string()
}

fn generate_anonymous_client_id() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut h1 = RandomState::new().build_hasher();
    h1.write_u128(now);
    h1.write_u32(std::process::id());
    let a = h1.finish();
    let mut h2 = RandomState::new().build_hasher();
    h2.write_u64(a.rotate_left(17));
    h2.write_u128(now.wrapping_mul(6364136223846793005));
    let b = h2.finish();
    format!("{:016x}", a ^ b)
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            lang: default_lang(),
            steam_path_override: String::new(),
            api_base: default_api_base(),
            client_id: generate_anonymous_client_id(),
        }
    }
}

/// Public trainer item matching the TweakCove JSON contract.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainerCatalogItem {
    pub appid: String,
    pub name: String,
    #[serde(default)]
    pub en_name: String,
    #[serde(default = "default_ver")]
    pub version: String,
    #[serde(default = "default_hotkey")]
    pub hotkey: String,
    #[serde(default)]
    pub features: Vec<String>,
    #[serde(default)]
    pub en_features: Vec<String>,
    #[serde(default)]
    pub full_features: serde_json::Value,
    #[serde(default)]
    pub en_full_features: serde_json::Value,
    #[serde(default)]
    pub cover_url: String,
    #[serde(default)]
    pub download_url: String,
    #[serde(default)]
    pub download_urls: Vec<String>,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub mirror_count: usize,
    #[serde(default)]
    pub zip_sha256: String,
    #[serde(default)]
    pub files_sha256: HashMap<String, String>,
}

fn default_ver() -> String {
    "v1.0".to_string()
}

fn default_hotkey() -> String {
    "F9".to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MatchedCache {
    #[serde(default)]
    pub total_count: usize,
    #[serde(default)]
    pub matched: Vec<TrainerCatalogItem>,
    #[serde(default)]
    pub featured: Vec<TrainerCatalogItem>,
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join("TweakCove");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn covers_cache_dir() -> PathBuf {
    let dir = data_dir().join("covers");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn downloads_cache_dir() -> PathBuf {
    let dir = data_dir().join("downloads");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn webview_data_dir() -> PathBuf {
    let dir = data_dir().join("webview2");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn matched_cache_path() -> PathBuf {
    data_dir().join("matched_cache.json")
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&text) {
            let mut dirty = false;
            if cfg.theme != "dark" && cfg.theme != "light" {
                cfg.theme = "dark".to_string();
                dirty = true;
            }
            if cfg.lang != "auto" && cfg.lang != "zh" && cfg.lang != "en" {
                cfg.lang = "auto".to_string();
                dirty = true;
            }
            let api_trim = cfg.api_base.trim().trim_end_matches('/').to_ascii_lowercase();
            if api_trim.is_empty() {
                cfg.api_base = DEFAULT_API_BASE.to_string();
                dirty = true;
            }
            if cfg.client_id.trim().len() < 8 {
                cfg.client_id = generate_anonymous_client_id();
                dirty = true;
            }
            if dirty {
                save_config(&cfg);
            }
            return cfg;
        }
    }
    let cfg = AppConfig::default();
    save_config(&cfg);
    cfg
}

pub fn save_config(cfg: &AppConfig) {
    let path = config_path();
    let tmp = path.with_extension("json.tmp");
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }
}

pub fn load_matched_cache() -> MatchedCache {
    let path = matched_cache_path();
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(c) = serde_json::from_str::<MatchedCache>(&text) {
            return c;
        }
    }
    MatchedCache::default()
}

pub fn save_matched_cache(cache: &MatchedCache) {
    let path = matched_cache_path();
    let tmp = path.with_extension("json.tmp");
    if let Ok(json) = serde_json::to_string(cache) {
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }
}
