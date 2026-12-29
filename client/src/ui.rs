//! TweakCove 1020×660 Flagship Frameless Desktop Window (tao + wry WebView2)
//! - Privacy-safe backend match (`POST /api/match.php`) & on-demand search (`GET /api/search.php`)
//! - Sorts installed Steam games by `LastUpdated` DESC (newest-installed game always first!)
//! - Full version-comparison update chain + archived `readme.txt` viewer ("查看使用方法")
//! - Zero-residue close lifecycle (Guard OFF -> hard exit; Guard ON -> minimize to tray)

use std::borrow::Cow;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Icon, WindowBuilder};
use wry::{PageLoadEvent, WebContext, WebViewBuilder};

use crate::config::{
    covers_cache_dir, load_config, load_matched_cache, save_config, save_matched_cache,
    webview_data_dir, AppConfig, MatchedCache, TrainerCatalogItem, APP_VERSION,
};
use crate::deploy::{deploy_to_steam_game, manual_install_to_folder, uninstall_from_steam_game};
use crate::security::{
    clean_steam_junk_selected, run_security_audit, scan_steam_junk, JunkCategory,
    SecurityAuditReport,
};
use crate::sha256::sha256_file;
use crate::steam::{
    find_local_steam_vertical_cover, get_steam_install_path, normalize_display_version,
    read_installed_readme, scan_installed_steam_games, SteamInstalledGame,
};
use crate::win_api::{
    app_icon_rgba_32, detect_system_lang_is_zh, get_primary_work_area_logical,
    hide_window_by_hwnd, http_download_to_file_with_progress, http_request, launch_exe_with_arg,
    notify_tray_balloon, open_target, pick_folder_dialog, show_error_dialog, show_window_by_hwnd,
    start_tray_icon, stop_tray_icon, TrayCmd, MAIN_WINDOW_TITLE,
};

const APP_HTML: &str = include_str!("ui/app.html");

#[derive(Debug)]
enum UiEvent {
    FromJs(String),
    PushJs(String, String),
    ShowFromTray,
    QuitCompletely,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UpdateInfo {
    #[serde(default)]
    version: String,
    #[serde(default)]
    changelog: String,
    #[serde(default)]
    exe_url: String,
    #[serde(default)]
    exe_sha256: String,
    #[serde(default)]
    download_url: String,
    #[serde(default)]
    published_at: String,
}

#[derive(Default)]
struct AppState {
    config: AppConfig,
    /// Only locally-installed matched trainers (privacy-safe; sorted by newest install/deploy/play)
    matched: Vec<TrainerCatalogItem>,
    /// Current on-demand search results (populated only while searching)
    search_results: Vec<TrainerCatalogItem>,
    total_catalog_count: usize,
    steam_path_detected: String,
    steam_games: HashMap<String, SteamInstalledGame>,
    audit: Option<SecurityAuditReport>,
    junk: Vec<JunkCategory>,
    sync_note: String,
    syncing: bool,
    pending_update: Option<UpdateInfo>,
}

#[derive(Serialize)]
struct UiSnapshot {
    app_version: &'static str,
    effective_lang: &'static str,
    config: AppConfig,
    steam_path_detected: String,
    matched: Vec<TrainerCatalogItem>,
    total_catalog_count: usize,
    steam_games: HashMap<String, SteamInstalledGame>,
    audit: Option<SecurityAuditReport>,
    junk: Vec<JunkCategory>,
    sync_note: String,
    syncing: bool,
}

#[derive(Deserialize)]
struct JsMsg {
    action: String,
    #[serde(default)]
    appid: String,
    #[serde(default)]
    query: String,
    #[serde(default)]
    theme: String,
    #[serde(default)]
    lang: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    steam_path: String,
    #[serde(default)]
    api_base: String,
    #[serde(default)]
    game_name: String,
    #[serde(default)]
    note: String,
    #[serde(default)]
    ids: Vec<String>,
}

#[derive(Deserialize)]
struct MatchApiResp {
    #[serde(default)]
    ok: bool,
    #[serde(default)]
    total_count: usize,
    #[serde(default)]
    matched: Vec<TrainerCatalogItem>,
}

#[derive(Deserialize)]
struct SearchApiResp {
    #[serde(default)]
    ok: bool,
    #[serde(default)]
    total_count: usize,
    #[serde(default)]
    items: Vec<TrainerCatalogItem>,
}

#[derive(Deserialize)]
struct RawSharedTrainerEntry {
    #[serde(default)]
    name: String,
    #[serde(default)]
    en_name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    hotkey: String,
    #[serde(default)]
    features: serde_json::Value,
    #[serde(default)]
    en_features: Vec<String>,
    #[serde(default)]
    full_features: serde_json::Value,
    #[serde(default)]
    en_full_features: serde_json::Value,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    urls: Vec<String>,
    #[serde(default)]
    zip_sha256: String,
    #[serde(default)]
    files_sha256: HashMap<String, String>,
}

fn resolve_effective_lang(cfg_lang: &str) -> &'static str {
    match cfg_lang {
        "zh" => "zh",
        "en" => "en",
        _ => {
            if detect_system_lang_is_zh() {
                "zh"
            } else {
                "en"
            }
        }
    }
}

fn is_en_mode(st: &Arc<Mutex<AppState>>) -> bool {
    let lang = st.lock().unwrap().config.lang.clone();
    resolve_effective_lang(&lang) == "en"
}

fn build_snapshot(st: &Arc<Mutex<AppState>>) -> UiSnapshot {
    let g = st.lock().unwrap();
    UiSnapshot {
        app_version: APP_VERSION,
        effective_lang: resolve_effective_lang(&g.config.lang),
        config: g.config.clone(),
        steam_path_detected: g.steam_path_detected.clone(),
        matched: g.matched.clone(),
        total_catalog_count: g.total_catalog_count,
        steam_games: g.steam_games.clone(),
        audit: g.audit.clone(),
        junk: g.junk.clone(),
        sync_note: g.sync_note.clone(),
        syncing: g.syncing,
    }
}

fn push_snapshot(proxy: &EventLoopProxy<UiEvent>, st: &Arc<Mutex<AppState>>) {
    if let Ok(json) = serde_json::to_string(&build_snapshot(st)) {
        let _ = proxy.send_event(UiEvent::PushJs("onState".to_string(), json));
    }
}

fn push_toast(proxy: &EventLoopProxy<UiEvent>, tone: &str, message: &str) {
    let json = serde_json::json!({ "tone": tone, "message": message }).to_string();
    let _ = proxy.send_event(UiEvent::PushJs("onToast".to_string(), json));
}

fn push_event(proxy: &EventLoopProxy<UiEvent>, fn_name: &str, payload: serde_json::Value) {
    let _ = proxy.send_event(UiEvent::PushJs(fn_name.to_string(), payload.to_string()));
}

/// Strip legacy noisy suffixes like "多功能修改器 (v1.0)" and extract English title from "(...)".
fn clean_legacy_title(raw_name: &str, existing_en: &str) -> (String, String, Option<String>) {
    let mut name = raw_name.trim().to_string();
    let mut en = existing_en.trim().to_string();
    let mut extracted_ver: Option<String> = None;

    // Strip trailing "(v1.0)" or "(1.0)"
    if let Some(open) = name.rfind('(') {
        if name.ends_with(')') && open + 1 < name.len() - 1 {
            let inside = name[open + 1..name.len() - 1].trim();
            let stripped = inside.trim_start_matches(['v', 'V']);
            if !stripped.is_empty() && stripped.chars().all(|c| c.is_ascii_digit() || c == '.') {
                extracted_ver = Some(stripped.to_string());
                name = name[..open].trim().to_string();
            }
        }
    }

    // Extract English parenthetical if `en_name` not provided
    if en.is_empty() {
        if let Some(open) = name.find('(') {
            if let Some(rel_close) = name[open + 1..].find(')') {
                let close = open + 1 + rel_close;
                let inside = name[open + 1..close].trim();
                if inside.len() >= 2
                    && inside
                        .chars()
                        .next()
                        .map(|c| c.is_ascii_alphanumeric())
                        .unwrap_or(false)
                {
                    en = inside.to_string();
                    name = format!("{}{}", name[..open].trim_end(), name[close + 1..].trim_start())
                        .trim()
                        .to_string();
                }
            }
        }
    }

    for suffix in [
        "纯本地简中修改器",
        "双语全功能修改器",
        "游戏内中文修改器",
        "多功能修改器",
        "全功能修改器",
        "全解锁修改器",
        "综合修改器",
        "护肝修改器",
        "双语修改器",
        "修改器",
    ] {
        if let Some(s) = name.strip_suffix(suffix) {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                name = trimmed.to_string();
            }
            break;
        }
    }

    if name.is_empty() {
        name = raw_name.trim().to_string();
    }
    (name, en, extracted_ver)
}

/// Optional local `trainers.json` next to TweakCove.exe for offline/pre-deploy local testing.
fn load_sidecar_pool(api_base: &str) -> Vec<TrainerCatalogItem> {
    let Ok(exe) = std::env::current_exe() else {
        return Vec::new();
    };
    let Some(dir) = exe.parent() else {
        return Vec::new();
    };
    let p = dir.join("trainers.json");
    let Ok(txt) = fs::read_to_string(&p) else {
        return Vec::new();
    };

    if let Ok(items) = serde_json::from_str::<Vec<TrainerCatalogItem>>(&txt) {
        return items;
    }
    let Ok(map) = serde_json::from_str::<HashMap<String, RawSharedTrainerEntry>>(&txt) else {
        return Vec::new();
    };
    let base = api_base.trim_end_matches('/');
    let mut out = Vec::new();
    for (appid, e) in map {
        if !appid.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let (clean_name, clean_en, ver_from_name) = clean_legacy_title(&e.name, &e.en_name);
        let raw_ver = if !e.version.trim().is_empty() {
            e.version.clone()
        } else {
            ver_from_name.unwrap_or_else(|| "1.0".to_string())
        };
        let mut features = Vec::new();
        if let Some(arr) = e.features.as_array() {
            for v in arr {
                if let Some(s) = v.as_str() {
                    if !s.trim().is_empty() {
                        features.push(s.trim().to_string());
                    }
                }
            }
        }
        let hk = if e.hotkey.trim().is_empty() {
            "F9".to_string()
        } else {
            e.hotkey.trim().to_string()
        };
        if features.is_empty() {
            features = vec![
                format!("{} 呼出", hk),
                "轻度护肝".to_string(),
                "强力辅助".to_string(),
            ];
        }
        let dl_url = if !e.urls.is_empty() {
            e.urls[0].clone()
        } else {
            format!("{}/api/download.php?appid={}", base, appid)
        };
        out.push(TrainerCatalogItem {
            appid: appid.clone(),
            name: clean_name,
            en_name: clean_en,
            version: normalize_display_version(&raw_ver),
            hotkey: hk,
            features,
            en_features: e.en_features,
            full_features: e.full_features,
            en_full_features: e.en_full_features,
            cover_url: format!("{}/api/cover.php?appid={}", base, appid),
            download_url: dl_url,
            download_urls: e.urls.clone(),
            size: e.size,
            mirror_count: e.urls.len().max(1),
            zip_sha256: e.zip_sha256,
            files_sha256: e.files_sha256,
        });
    }
    out
}

fn sort_by_newest_installed(
    items: &mut [TrainerCatalogItem],
    steam_games: &HashMap<String, SteamInstalledGame>,
) {
    let activity_ts = |appid: &str| -> u64 {
        steam_games
            .get(appid)
            .map(|g| g.deployed_at.max(g.last_updated).max(g.last_played))
            .unwrap_or(0)
    };
    items.sort_by(|a, b| {
        let ta = activity_ts(&a.appid);
        let tb = activity_ts(&b.appid);
        tb.cmp(&ta).then_with(|| a.name.cmp(&b.name))
    });
}

fn fetch_remote_match(
    api_base: &str,
    installed_appids: &[String],
) -> Result<(usize, Vec<TrainerCatalogItem>), String> {
    let url = format!("{}/api/match.php", api_base.trim_end_matches('/'));
    let payload = serde_json::json!({ "appids": installed_appids }).to_string();
    let (status, body) = http_request("POST", &url, Some(payload.as_bytes()), 10_000)?;
    if status != 200 {
        return Err(format!("HTTP {}", status));
    }
    let resp: MatchApiResp = serde_json::from_slice(&body).map_err(|_| "解析响应失败".to_string())?;
    if !resp.ok {
        return Err("匹配接口返回失败".to_string());
    }
    Ok((resp.total_count, resp.matched))
}

fn url_encode_query(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            _ => {
                use std::fmt::Write;
                let _ = write!(&mut out, "%{:02X}", b);
            }
        }
    }
    out
}

fn fetch_remote_search(api_base: &str, query: &str) -> Result<(usize, Vec<TrainerCatalogItem>), String> {
    let url = format!(
        "{}/api/search.php?q={}",
        api_base.trim_end_matches('/'),
        url_encode_query(query)
    );
    let (status, body) = http_request("GET", &url, None, 8_000)?;
    if status != 200 {
        return Err(format!("HTTP {}", status));
    }
    let resp: SearchApiResp = serde_json::from_slice(&body).map_err(|_| "解析搜索失败".to_string())?;
    if !resp.ok {
        return Err("搜索接口返回失败".to_string());
    }
    Ok((resp.total_count, resp.items))
}

fn parse_semver(raw: &str) -> Vec<u32> {
    raw.trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map(|p| p.parse::<u32>().unwrap_or(0))
        .collect()
}

fn is_newer_version(remote: &str, local: &str) -> bool {
    let r = parse_semver(remote);
    let l = parse_semver(local);
    let len = r.len().max(l.len());
    for i in 0..len {
        let rv = *r.get(i).unwrap_or(&0);
        let lv = *l.get(i).unwrap_or(&0);
        if rv != lv {
            return rv > lv;
        }
    }
    false
}

fn fetch_update_info(api_base: &str) -> Result<UpdateInfo, String> {
    let url = format!("{}/api/update.php", api_base.trim_end_matches('/'));
    let (status, bytes) = http_request("GET", &url, None, 8_000)?;
    if status != 200 {
        return Err(format!("HTTP {}", status));
    }
    let info: UpdateInfo = serde_json::from_slice(&bytes).map_err(|_| "更新信息解析失败".to_string())?;
    if info.version.trim().is_empty() {
        return Err("无效的版本响应".to_string());
    }
    Ok(info)
}

fn refresh_steam_and_match_async(st: Arc<Mutex<AppState>>, proxy: EventLoopProxy<UiEvent>) {
    // Run Steam junk scan independently so thousands of htmlcache files NEVER delay trainer matching
    {
        let st_junk = Arc::clone(&st);
        let p_junk = proxy.clone();
        std::thread::spawn(move || {
            let steam_ovr = st_junk.lock().unwrap().config.steam_path_override.clone();
            let junk = scan_steam_junk(&steam_ovr);
            {
                let mut g = st_junk.lock().unwrap();
                g.junk = junk;
            }
            push_snapshot(&p_junk, &st_junk);
        });
    }

    std::thread::spawn(move || {
        let (steam_ovr, api_base) = {
            let mut g = st.lock().unwrap();
            g.syncing = true;
            (
                g.config.steam_path_override.clone(),
                g.config.api_base.clone(),
            )
        };

        // 1. Scan local Steam libraries immediately (fast: only reads appmanifest_*.acf)
        let detected_root = get_steam_install_path(&steam_ovr)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let games = scan_installed_steam_games(&steam_ovr);
        let installed_ids: Vec<String> = games.keys().cloned().collect();

        // Preload local sidecar or cached matched items for instant first paint
        let sidecar = load_sidecar_pool(&api_base);
        let (mut initial_matched, initial_total, note) = if !sidecar.is_empty() {
            let total = sidecar.len();
            let hits: Vec<TrainerCatalogItem> = sidecar
                .into_iter()
                .filter(|x| games.contains_key(&x.appid))
                .collect();
            (hits, total, "本地清单就绪".to_string())
        } else {
            let cached = load_matched_cache();
            let hits: Vec<TrainerCatalogItem> = cached
                .matched
                .into_iter()
                .filter(|x| games.contains_key(&x.appid))
                .collect();
            (hits, cached.total_count, String::new())
        };
        sort_by_newest_installed(&mut initial_matched, &games);

        {
            let mut g = st.lock().unwrap();
            g.steam_path_detected = detected_root;
            g.steam_games = games.clone();
            if !initial_matched.is_empty() {
                g.matched = initial_matched;
                g.total_catalog_count = initial_total;
                g.sync_note = note;
            } else {
                sort_by_newest_installed(&mut g.matched, &games);
                if g.total_catalog_count == 0 {
                    g.total_catalog_count = initial_total;
                }
            }
        }
        push_snapshot(&proxy, &st);

        // 2. Query remote POST /api/match.php (IMPORTANT: release Mutex guard BEFORE push_snapshot!)
        match fetch_remote_match(&api_base, &installed_ids) {
            Ok((total_count, mut matched)) => {
                sort_by_newest_installed(&mut matched, &games);
                save_matched_cache(&MatchedCache {
                    total_count,
                    matched: matched.clone(),
                });
                {
                    let mut g = st.lock().unwrap();
                    g.matched = matched;
                    g.total_catalog_count = total_count;
                    g.sync_note = "已同步云端".to_string();
                    g.syncing = false;
                }
                push_snapshot(&proxy, &st);
            }
            Err(_) => {
                {
                    let mut g = st.lock().unwrap();
                    g.syncing = false;
                    if g.sync_note.is_empty() {
                        g.sync_note = "离线模式".to_string();
                    }
                }
                push_snapshot(&proxy, &st);
            }
        }

        // 3. Silent startup client self-update check (zero interruption if offline or up-to-date)
        if let Ok(info) = fetch_update_info(&api_base) {
            if is_newer_version(&info.version, APP_VERSION) {
                {
                    let mut g = st.lock().unwrap();
                    g.pending_update = Some(info.clone());
                }
                push_event(
                    &proxy,
                    "onUpdateAvailable",
                    serde_json::json!({ "info": info, "open_modal": false }),
                );
            }
        }
    });
}

fn find_item_by_appid(st: &Arc<Mutex<AppState>>, appid: &str) -> Option<TrainerCatalogItem> {
    let g = st.lock().unwrap();
    g.matched
        .iter()
        .chain(g.search_results.iter())
        .find(|x| x.appid == appid)
        .cloned()
}

fn spawn_guard_worker(st: Arc<Mutex<AppState>>, guard_running: Arc<AtomicBool>) {
    if guard_running.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let mut last_warned = false;
        while guard_running.load(Ordering::Relaxed) {
            let (steam_ovr, known, is_en) = {
                let g = st.lock().unwrap();
                (
                    g.config.steam_path_override.clone(),
                    g.matched.clone(),
                    resolve_effective_lang(&g.config.lang) == "en",
                )
            };
            let report = run_security_audit(&steam_ovr, &known, is_en);
            if !report.all_ok && !last_warned {
                last_warned = true;
                let msg = report
                    .findings
                    .first()
                    .cloned()
                    .unwrap_or_else(|| report.summary.clone());
                let title = if is_en {
                    "TweakCove Guard Alert"
                } else {
                    "TweakCove 安全提醒"
                };
                notify_tray_balloon(title, &msg, true);
            } else if report.all_ok {
                last_warned = false;
            }
            for _ in 0..60 {
                if !guard_running.load(Ordering::Relaxed) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    });
}

fn synthesize_readme(item: Option<&TrainerCatalogItem>, title: &str, hotkey: &str, is_en: bool) -> String {
    let mut lines: Vec<String> = Vec::new();
    if is_en {
        lines.push(format!("{} — Single-Player Trainer Guide", title));
        lines.push(String::new());
        lines.push("[How to Use]".to_string());
        lines.push(format!("- Launch {} normally via Steam.", title));
        lines.push(format!("- Press [{}] anytime in-game to show or hide the overlay.", hotkey));
        lines.push("- Automatically detects your OS language; toggle EN / 中文 at top-right.".to_string());
        if let Some(it) = item {
            let (l, p, o) = split_full_json(&it.en_full_features);
            if !l.is_empty() || !p.is_empty() || !o.is_empty() {
                lines.push(String::new());
                lines.push("[Full Options List]".to_string());
                if !l.is_empty() {
                    lines.push("Casual & Quality-of-Life:".to_string());
                    for (i, s) in l.iter().enumerate() {
                        lines.push(format!("  {}. {}", i + 1, s));
                    }
                }
                if !p.is_empty() {
                    if !l.is_empty() {
                        lines.push(String::new());
                    }
                    lines.push("Power Cheats:".to_string());
                    for (i, s) in p.iter().enumerate() {
                        lines.push(format!("  {}. {}", i + 1, s));
                    }
                }
                if !o.is_empty() {
                    for (i, s) in o.iter().enumerate() {
                        lines.push(format!("  {}. {}", i + 1, s));
                    }
                }
            }
        }
        lines.push(String::new());
        lines.push("[Uninstall]".to_string());
        lines.push("- Close the game and click Uninstall here to restore your game folder cleanly.".to_string());
    } else {
        lines.push(format!("《{}》单机修改器 使用说明", title));
        lines.push(String::new());
        lines.push("【呼出方式】".to_string());
        lines.push(format!("- 正常通过 Steam 启动《{}》。", title));
        lines.push(format!("- 进入游戏后随时按 【{}】 呼出或隐藏修改器面板。", hotkey));
        lines.push("- 自动跟随系统语言，右上角可随时切换中/英文。".to_string());
        if let Some(it) = item {
            let (l, p, o) = split_full_json(&it.full_features);
            if !l.is_empty() || !p.is_empty() || !o.is_empty() {
                lines.push(String::new());
                lines.push("【完整功能清单】".to_string());
                if !l.is_empty() {
                    lines.push("轻度护肝：".to_string());
                    for (i, s) in l.iter().enumerate() {
                        lines.push(format!("  {}. {}", i + 1, s));
                    }
                }
                if !p.is_empty() {
                    if !l.is_empty() {
                        lines.push(String::new());
                    }
                    lines.push("强力模式：".to_string());
                    for (i, s) in p.iter().enumerate() {
                        lines.push(format!("  {}. {}", i + 1, s));
                    }
                }
                if !o.is_empty() {
                    for (i, s) in o.iter().enumerate() {
                        lines.push(format!("  {}. {}", i + 1, s));
                    }
                }
            }
        }
        lines.push(String::new());
        lines.push("【卸载还原】".to_string());
        lines.push("- 关闭游戏后回到本工具点击「卸载」即可一键还原游戏目录。".to_string());
    }
    lines.join("\n")
}

fn split_full_json(val: &serde_json::Value) -> (Vec<String>, Vec<String>, Vec<String>) {
    let take_arr = |v: Option<&serde_json::Value>| -> Vec<String> {
        v.and_then(|x| x.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|i| i.as_str().map(|s| s.trim().to_string()))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    };
    if let Some(obj) = val.as_object() {
        (
            take_arr(obj.get("light")),
            take_arr(obj.get("power")),
            take_arr(obj.get("other")),
        )
    } else if val.is_array() {
        (Vec::new(), Vec::new(), take_arr(Some(val)))
    } else {
        (Vec::new(), Vec::new(), Vec::new())
    }
}

fn resolve_cover_bytes(steam_override: &str, api_base: &str, appid: &str) -> Option<(&'static str, Vec<u8>)> {
    if appid.is_empty() || !appid.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if let Some(local_path) = find_local_steam_vertical_cover(steam_override, appid) {
        if let Ok(bytes) = fs::read(&local_path) {
            if bytes.len() > 100 {
                return Some(("image/jpeg", bytes));
            }
        }
    }
    let cache_file = covers_cache_dir().join(format!("{}.webp", appid));
    if cache_file.is_file() {
        if let Ok(bytes) = fs::read(&cache_file) {
            if bytes.len() > 100 {
                return Some(("image/webp", bytes));
            }
        }
    }
    let url = format!("{}/api/cover.php?appid={}", api_base.trim_end_matches('/'), appid);
    if let Ok((200, bytes)) = http_request("GET", &url, None, 8_000) {
        if bytes.len() > 100 {
            let tmp = cache_file.with_extension("webp.tmp");
            if fs::write(&tmp, &bytes).is_ok() {
                let _ = fs::rename(&tmp, &cache_file);
            }
            let mime = if bytes.starts_with(b"RIFF") {
                "image/webp"
            } else if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
                "image/png"
            } else {
                "image/jpeg"
            };
            return Some((mime, bytes));
        }
    }
    None
}

pub fn run_ui() {
    let cfg = load_config();
    let initial_bg = if cfg.theme == "light" {
        (246, 242, 235, 255)
    } else {
        (10, 12, 16, 255)
    };

    let state = Arc::new(Mutex::new(AppState {
        config: cfg.clone(),
        ..Default::default()
    }));
    let guard_running = Arc::new(AtomicBool::new(false));

    let event_loop = EventLoopBuilder::<UiEvent>::with_user_event().build();
    let icon = Icon::from_rgba(app_icon_rgba_32(), 32, 32).ok();

    let (work_w, work_h) = get_primary_work_area_logical();
    let init_w = 1020.0_f64.min((work_w - 36.0).max(860.0));
    let init_h = 660.0_f64.min((work_h - 36.0).max(560.0));

    let window = WindowBuilder::new()
        .with_title(MAIN_WINDOW_TITLE)
        .with_inner_size(LogicalSize::new(init_w, init_h))
        .with_min_inner_size(LogicalSize::new(860.0, 560.0))
        .with_resizable(true)
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .with_window_icon(icon.clone())
        .with_taskbar_icon(icon)
        .build(&event_loop);

    let Ok(window) = window else {
        show_error_dialog("启动失败", "未能创建 TweakCove 主窗口。");
        return;
    };

    let hwnd_raw = window.hwnd();
    let proxy_tray = event_loop.create_proxy();
    let start_tray_and_guard = {
        let st = Arc::clone(&state);
        let gr = Arc::clone(&guard_running);
        move || {
            let p = proxy_tray.clone();
            start_tray_icon(Arc::new(move |cmd| match cmd {
                TrayCmd::ShowWindow => {
                    let _ = p.send_event(UiEvent::ShowFromTray);
                }
                TrayCmd::QuitApp => {
                    let _ = p.send_event(UiEvent::QuitCompletely);
                }
            }));
            spawn_guard_worker(Arc::clone(&st), Arc::clone(&gr));
        }
    };

    if cfg.shield_enabled {
        start_tray_and_guard();
    }

    let proxy_ipc = event_loop.create_proxy();
    let proxy_load = event_loop.create_proxy();
    let st_load = Arc::clone(&state);
    let st_proto = Arc::clone(&state);

    let mut web_ctx = WebContext::new(Some(webview_data_dir()));
    let builder = WebViewBuilder::new_with_web_context(&mut web_ctx)
        .with_html(APP_HTML)
        .with_background_color(initial_bg)
        .with_devtools(cfg!(debug_assertions))
        .with_hotkeys_zoom(false)
        .with_asynchronous_custom_protocol("tcimg".into(), move |_wv_id, req, responder| {
            let path = req.uri().path().to_string();
            let appid = path
                .trim_start_matches('/')
                .strip_prefix("cover/")
                .unwrap_or("")
                .trim_end_matches('/')
                .to_string();
            let (steam_ovr, api_base) = {
                let g = st_proto.lock().unwrap();
                (
                    g.config.steam_path_override.clone(),
                    g.config.api_base.clone(),
                )
            };
            std::thread::spawn(move || {
                let resp = match resolve_cover_bytes(&steam_ovr, &api_base, &appid) {
                    Some((mime, bytes)) => wry::http::Response::builder()
                        .status(200)
                        .header("Content-Type", mime)
                        .header("Cache-Control", "public, max-age=86400")
                        .header("Access-Control-Allow-Origin", "*")
                        .body(Cow::Owned(bytes))
                        .unwrap(),
                    None => wry::http::Response::builder()
                        .status(404)
                        .header("Access-Control-Allow-Origin", "*")
                        .body(Cow::Borrowed(&[][..]))
                        .unwrap(),
                };
                responder.respond(resp);
            });
        })
        .with_ipc_handler(move |req| {
            let _ = proxy_ipc.send_event(UiEvent::FromJs(req.body().to_string()));
        })
        .with_on_page_load_handler(move |ev, _| {
            if matches!(ev, PageLoadEvent::Finished) {
                refresh_steam_and_match_async(Arc::clone(&st_load), proxy_load.clone());
            }
        });

    let Ok(webview) = builder.build(&window) else {
        stop_tray_icon();
        guard_running.store(false, Ordering::SeqCst);
        show_error_dialog("初始化失败", "WebView2 渲染引擎初始化失败。");
        return;
    };

    let proxy_main = event_loop.create_proxy();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                let shield_on = state.lock().unwrap().config.shield_enabled;
                if shield_on {
                    hide_window_by_hwnd(hwnd_raw);
                } else {
                    guard_running.store(false, Ordering::SeqCst);
                    stop_tray_icon();
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(UiEvent::ShowFromTray) => {
                show_window_by_hwnd(hwnd_raw);
            }
            Event::UserEvent(UiEvent::QuitCompletely) => {
                guard_running.store(false, Ordering::SeqCst);
                stop_tray_icon();
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UiEvent::PushJs(fn_name, payload)) => {
                let safe = payload
                    .replace('\u{2028}', "\\u2028")
                    .replace('\u{2029}', "\\u2029");
                let script = format!("window.{} && window.{}({});", fn_name, fn_name, safe);
                let _ = webview.evaluate_script(&script);
            }
            Event::UserEvent(UiEvent::FromJs(raw)) => {
                let Ok(msg) = serde_json::from_str::<JsMsg>(&raw) else {
                    return;
                };
                match msg.action.as_str() {
                    "drag" => {
                        let _ = window.drag_window();
                    }
                    "minimize" => {
                        window.set_minimized(true);
                    }
                    "close" => {
                        let shield_on = state.lock().unwrap().config.shield_enabled;
                        if shield_on {
                            hide_window_by_hwnd(hwnd_raw);
                        } else {
                            guard_running.store(false, Ordering::SeqCst);
                            stop_tray_icon();
                            *control_flow = ControlFlow::Exit;
                        }
                    }
                    "set_theme" => {
                        let t = if msg.theme == "light" { "light" } else { "dark" };
                        {
                            let mut g = state.lock().unwrap();
                            g.config.theme = t.to_string();
                            save_config(&g.config);
                        }
                        push_snapshot(&proxy_main, &state);
                    }
                    "set_lang" => {
                        let l = match msg.lang.as_str() {
                            "zh" => "zh",
                            "en" => "en",
                            _ => "auto",
                        };
                        {
                            let mut g = state.lock().unwrap();
                            g.config.lang = l.to_string();
                            save_config(&g.config);
                        }
                        push_snapshot(&proxy_main, &state);
                    }
                    "open_url" => {
                        let u = msg.url.trim();
                        if u.starts_with("https://") || u.starts_with("http://") {
                            open_target(u);
                        }
                    }
                    "refresh" => {
                        refresh_steam_and_match_async(Arc::clone(&state), proxy_main.clone());
                    }
                    "search" => {
                        let q = msg.query.trim().to_string();
                        if q.is_empty() {
                            state.lock().unwrap().search_results.clear();
                            push_event(
                                &proxy_main,
                                "onSearchResult",
                                serde_json::json!({ "query": "", "items": [] }),
                            );
                            return;
                        }
                        let st = Arc::clone(&state);
                        let p = proxy_main.clone();
                        std::thread::spawn(move || {
                            let api_base = st.lock().unwrap().config.api_base.clone();
                            let items = match fetch_remote_search(&api_base, &q) {
                                Ok((total, hits)) => {
                                    let mut g = st.lock().unwrap();
                                    if total > 0 {
                                        g.total_catalog_count = total;
                                    }
                                    hits
                                }
                                Err(_) => {
                                    // Local fallback: search sidecar trainers.json + matched cache
                                    let q_low = q.to_lowercase();
                                    let mut pool = load_sidecar_pool(&api_base);
                                    if pool.is_empty() {
                                        pool = st.lock().unwrap().matched.clone();
                                    }
                                    pool.into_iter()
                                        .filter(|x| {
                                            x.appid.contains(&q)
                                                || x.name.to_lowercase().contains(&q_low)
                                                || x.en_name.to_lowercase().contains(&q_low)
                                        })
                                        .take(20)
                                        .collect()
                                }
                            };
                            {
                                let mut g = st.lock().unwrap();
                                g.search_results = items.clone();
                            }
                            push_event(
                                &p,
                                "onSearchResult",
                                serde_json::json!({ "query": q, "items": items }),
                            );
                        });
                    }
                    "read_readme" => {
                        let appid = msg.appid.clone();
                        let (item_opt, root_opt) = {
                            let g = state.lock().unwrap();
                            (
                                g.matched
                                    .iter()
                                    .chain(g.search_results.iter())
                                    .find(|x| x.appid == appid)
                                    .cloned(),
                                g.steam_games.get(&appid).map(|x| PathBuf::from(&x.game_root)),
                            )
                        };
                        let is_en = is_en_mode(&state);
                        let title = item_opt
                            .as_ref()
                            .map(|x| {
                                if is_en && !x.en_name.is_empty() {
                                    x.en_name.clone()
                                } else {
                                    x.name.clone()
                                }
                            })
                            .unwrap_or_else(|| appid.clone());
                        let hotkey = item_opt
                            .as_ref()
                            .map(|x| x.hotkey.clone())
                            .unwrap_or_else(|| "F9".to_string());
                        let content = root_opt
                            .and_then(|r| read_installed_readme(&r, &appid, is_en))
                            .unwrap_or_else(|| {
                                synthesize_readme(item_opt.as_ref(), &title, &hotkey, is_en)
                            });
                        push_event(
                            &proxy_main,
                            "onReadme",
                            serde_json::json!({
                                "appid": appid,
                                "title": title,
                                "hotkey": hotkey,
                                "content": content
                            }),
                        );
                    }
                    "open_game_dir" => {
                        let root_opt = state
                            .lock()
                            .unwrap()
                            .steam_games
                            .get(&msg.appid)
                            .map(|x| x.game_root.clone());
                        if let Some(dir) = root_opt {
                            open_target(&dir);
                        }
                    }
                    "deploy_steam" => {
                        let appid = msg.appid.clone();
                        let st = Arc::clone(&state);
                        let p = proxy_main.clone();
                        std::thread::spawn(move || {
                            let item_opt = find_item_by_appid(&st, &appid);
                            let game_root_opt = st
                                .lock()
                                .unwrap()
                                .steam_games
                                .get(&appid)
                                .map(|x| PathBuf::from(&x.game_root));
                            let en = is_en_mode(&st);
                            let (Some(item), Some(game_root)) = (item_opt, game_root_opt) else {
                                push_event(
                                    &p,
                                    "onActionDone",
                                    serde_json::json!({ "appid": appid, "ok": false }),
                                );
                                push_toast(
                                    &p,
                                    "warn",
                                    if en {
                                        "Steam install folder not found for this game"
                                    } else {
                                        "未找到该游戏的 Steam 安装目录"
                                    },
                                );
                                return;
                            };
                            let p_prog = p.clone();
                            let id_prog = appid.clone();
                            match deploy_to_steam_game(&item, &game_root, en, move |pct| {
                                push_event(
                                    &p_prog,
                                    "onProgress",
                                    serde_json::json!({ "appid": id_prog, "percent": pct }),
                                );
                            }) {
                                Ok(ver) => {
                                    let steam_ovr = st.lock().unwrap().config.steam_path_override.clone();
                                    let refreshed = scan_installed_steam_games(&steam_ovr);
                                    {
                                        let mut g = st.lock().unwrap();
                                        g.steam_games = refreshed.clone();
                                        if !g.matched.iter().any(|x| x.appid == item.appid) {
                                            g.matched.push(item.clone());
                                        }
                                        sort_by_newest_installed(&mut g.matched, &refreshed);
                                    }
                                    push_snapshot(&p, &st);
                                    push_event(
                                        &p,
                                        "onActionDone",
                                        serde_json::json!({ "appid": appid, "ok": true, "deployed": true }),
                                    );
                                let en = is_en_mode(&st);
                                push_toast(
                                    &p,
                                    "ok",
                                    &if en {
                                        format!("{} {} installed — press {} in-game", item.en_name.as_str().is_empty().then(|| item.name.as_str()).unwrap_or(&item.en_name), ver, item.hotkey)
                                    } else {
                                        format!("《{}》{} 安装完成，进游戏按 {} 呼出", item.name, ver, item.hotkey)
                                    },
                                );
                                }
                                Err(e) => {
                                    push_event(
                                        &p,
                                        "onActionDone",
                                        serde_json::json!({ "appid": appid, "ok": false }),
                                    );
                                    push_toast(&p, "warn", &e);
                                }
                            }
                        });
                    }
                    "uninstall_steam" => {
                        let appid = msg.appid.clone();
                        let st = Arc::clone(&state);
                        let p = proxy_main.clone();
                        std::thread::spawn(move || {
                            let en = is_en_mode(&st);
                            let name = find_item_by_appid(&st, &appid)
                                .map(|x| {
                                    if en && !x.en_name.is_empty() {
                                        x.en_name
                                    } else {
                                        x.name
                                    }
                                })
                                .unwrap_or_else(|| appid.clone());
                            let game_root_opt = st
                                .lock()
                                .unwrap()
                                .steam_games
                                .get(&appid)
                                .map(|x| PathBuf::from(&x.game_root));
                            let Some(game_root) = game_root_opt else {
                                push_toast(
                                    &p,
                                    "warn",
                                    if en {
                                        "Steam game folder not found"
                                    } else {
                                        "未找到 Steam 游戏目录"
                                    },
                                );
                                return;
                            };
                            match uninstall_from_steam_game(&appid, &game_root, en) {
                                Ok(()) => {
                                    let steam_ovr = st.lock().unwrap().config.steam_path_override.clone();
                                    let refreshed = scan_installed_steam_games(&steam_ovr);
                                    {
                                        let mut g = st.lock().unwrap();
                                        g.steam_games = refreshed.clone();
                                        sort_by_newest_installed(&mut g.matched, &refreshed);
                                    }
                                    push_snapshot(&p, &st);
                                    push_event(
                                        &p,
                                        "onActionDone",
                                        serde_json::json!({ "appid": appid, "ok": true, "deployed": false }),
                                    );
                                    let en = is_en_mode(&st);
                                    push_toast(
                                        &p,
                                        "ok",
                                        &if en {
                                            format!("Uninstalled {} and restored game folder", name)
                                        } else {
                                            format!("已卸载《{}》，游戏目录已还原", name)
                                        },
                                    );
                                }
                                Err(e) => {
                                    push_event(
                                        &p,
                                        "onActionDone",
                                        serde_json::json!({ "appid": appid, "ok": false }),
                                    );
                                    push_toast(&p, "warn", &e);
                                }
                            }
                        });
                    }
                    "manual_install" => {
                        let title = if is_en_mode(&state) {
                            "Select game root folder (installs directly without saving path)"
                        } else {
                            "选择游戏根目录（直接安装，不记录路径）"
                        };
                        let Some(folder) = pick_folder_dialog(hwnd_raw as _, title) else {
                            push_event(
                                &proxy_main,
                                "onActionDone",
                                serde_json::json!({ "appid": msg.appid, "ok": false }),
                            );
                            return;
                        };
                        let appid = msg.appid.clone();
                        let st = Arc::clone(&state);
                        let p = proxy_main.clone();
                        std::thread::spawn(move || {
                            let Some(item) = find_item_by_appid(&st, &appid) else {
                                push_event(
                                    &p,
                                    "onActionDone",
                                    serde_json::json!({ "appid": appid, "ok": false }),
                                );
                                return;
                            };
                            let en = is_en_mode(&st);
                            let p_prog = p.clone();
                            let id_prog = appid.clone();
                            match manual_install_to_folder(&item, &PathBuf::from(&folder), en, move |pct| {
                                push_event(
                                    &p_prog,
                                    "onProgress",
                                    serde_json::json!({ "appid": id_prog, "percent": pct }),
                                );
                            }) {
                                Ok(cnt) => {
                                    push_event(
                                        &p,
                                        "onActionDone",
                                        serde_json::json!({ "appid": appid, "ok": true, "manual": true }),
                                    );
                                    push_toast(
                                        &p,
                                        "ok",
                                        &if en {
                                            format!("Installed {} file(s) to selected folder — press {} in-game", cnt, item.hotkey)
                                        } else {
                                            format!("已安装 {} 个文件到所选目录，进游戏按 {} 呼出", cnt, item.hotkey)
                                        },
                                    );
                                }
                                Err(e) => {
                                    push_event(
                                        &p,
                                        "onActionDone",
                                        serde_json::json!({ "appid": appid, "ok": false }),
                                    );
                                    push_toast(&p, "warn", &e);
                                }
                            }
                        });
                    }
                    "toggle_shield" => {
                        let (now_on, first_notice) = {
                            let mut g = state.lock().unwrap();
                            g.config.shield_enabled = !g.config.shield_enabled;
                            let first = g.config.shield_enabled && !g.config.shield_noticed;
                            if first {
                                g.config.shield_noticed = true;
                            }
                            save_config(&g.config);
                            (g.config.shield_enabled, first)
                        };
                        let en = is_en_mode(&state);
                        if now_on {
                            start_tray_and_guard();
                            if first_notice {
                                push_toast(
                                    &proxy_main,
                                    "info",
                                    if en {
                                        "Guard enabled: closing minimizes to tray; turn off to exit completely"
                                    } else {
                                        "已开启守护：点 × 最小化至托盘，关闭后恢复彻底退出"
                                    },
                                );
                            } else {
                                push_toast(
                                    &proxy_main,
                                    "ok",
                                    if en {
                                        "Steam Security Guard enabled"
                                    } else {
                                        "Steam 安全守护已开启"
                                    },
                                );
                            }
                        } else {
                            guard_running.store(false, Ordering::SeqCst);
                            stop_tray_icon();
                            push_toast(
                                &proxy_main,
                                "ok",
                                if en {
                                    "Guard disabled: closing now exits completely"
                                } else {
                                    "已关闭守护：点 × 立即彻底退出"
                                },
                            );
                        }
                        push_snapshot(&proxy_main, &state);
                    }
                    "run_audit" => {
                        let st = Arc::clone(&state);
                        let p = proxy_main.clone();
                        std::thread::spawn(move || {
                        let (steam_ovr, known, is_en) = {
                            let g = st.lock().unwrap();
                            (
                                g.config.steam_path_override.clone(),
                                g.matched.clone(),
                                resolve_effective_lang(&g.config.lang) == "en",
                            )
                        };
                        let rep = run_security_audit(&steam_ovr, &known, is_en);
                            let msg = rep.summary.clone();
                            let ok = rep.all_ok;
                            {
                                let mut g = st.lock().unwrap();
                                g.audit = Some(rep);
                            }
                            push_snapshot(&p, &st);
                            push_event(&p, "onAuditDone", serde_json::json!({ "ok": ok }));
                            push_toast(&p, if ok { "ok" } else { "warn" }, &msg);
                        });
                    }
                    "dismiss_audit" => {
                        state.lock().unwrap().audit = None;
                        push_snapshot(&proxy_main, &state);
                    }
                    "scan_junk" => {
                        let st = Arc::clone(&state);
                        let p = proxy_main.clone();
                        std::thread::spawn(move || {
                            let steam_ovr = st.lock().unwrap().config.steam_path_override.clone();
                            let items = scan_steam_junk(&steam_ovr);
                            let total_mb = items.iter().map(|i| i.bytes).sum::<u64>() as f64
                                / (1024.0 * 1024.0);
                            {
                                let mut g = st.lock().unwrap();
                                g.junk = items;
                            }
                            push_snapshot(&p, &st);
                            push_event(&p, "onJunkDone", serde_json::json!({}));
                            let en = is_en_mode(&st);
                            push_toast(
                                &p,
                                "ok",
                                &if en {
                                    format!("Scan complete: {:.1} MB safe to clean", total_mb)
                                } else {
                                    format!("扫描完成：可安全清理 {:.1} MB", total_mb)
                                },
                            );
                        });
                    }
                    "clean_junk" => {
                        let ids = msg.ids.clone();
                        let st = Arc::clone(&state);
                        let p = proxy_main.clone();
                        std::thread::spawn(move || {
                            let steam_ovr = st.lock().unwrap().config.steam_path_override.clone();
                            let (freed, files) = clean_steam_junk_selected(&steam_ovr, &ids);
                            let refreshed = scan_steam_junk(&steam_ovr);
                            {
                                let mut g = st.lock().unwrap();
                                g.junk = refreshed;
                            }
                            push_snapshot(&p, &st);
                            push_event(&p, "onJunkDone", serde_json::json!({}));
                            let mb = freed as f64 / (1024.0 * 1024.0);
                            let en = is_en_mode(&st);
                            push_toast(
                                &p,
                                "ok",
                                &if en {
                                    format!("Cleaned {} file(s), freed {:.1} MB", files, mb)
                                } else {
                                    format!("已清理 {} 个文件，释放 {:.1} MB", files, mb)
                                },
                            );
                        });
                    }
                    "submit_wish" => {
                        let game_name = msg.game_name.trim().to_string();
                        let note = msg.note.trim().to_string();
                        let (api_base, en) = {
                            let g = state.lock().unwrap();
                            (g.config.api_base.clone(), resolve_effective_lang(&g.config.lang) == "en")
                        };
                        let p = proxy_main.clone();
                        std::thread::spawn(move || {
                            let url = format!("{}/api/wish.php", api_base.trim_end_matches('/'));
                            let body = serde_json::json!({
                                "game_name": game_name,
                                "note": note
                            })
                            .to_string();
                            match http_request("POST", &url, Some(body.as_bytes()), 10_000) {
                                Ok((200, _)) => push_toast(
                                    &p,
                                    "ok",
                                    if en {
                                        "Submitted to the free request queue"
                                    } else {
                                        "已提交到免费许愿池"
                                    },
                                ),
                                Ok((429, _)) => push_toast(
                                    &p,
                                    "warn",
                                    if en {
                                        "Too many requests — please try again later"
                                    } else {
                                        "提交过于频繁，请稍后再试"
                                    },
                                ),
                                Ok((code, _)) => push_toast(
                                    &p,
                                    "warn",
                                    &if en {
                                        format!("Submission failed (HTTP {})", code)
                                    } else {
                                        format!("提交失败 (HTTP {})", code)
                                    },
                                ),
                                Err(_) => push_toast(
                                    &p,
                                    "warn",
                                    if en {
                                        "Could not reach the request service"
                                    } else {
                                        "暂时无法连接许愿池接口"
                                    },
                                ),
                            }
                        });
                    }
                    "save_settings" => {
                        let en = {
                            let mut g = state.lock().unwrap();
                            g.config.steam_path_override = msg.steam_path.trim().to_string();
                            if !msg.api_base.trim().is_empty() {
                                g.config.api_base = msg.api_base.trim().trim_end_matches('/').to_string();
                            }
                            save_config(&g.config);
                            resolve_effective_lang(&g.config.lang) == "en"
                        };
                        refresh_steam_and_match_async(Arc::clone(&state), proxy_main.clone());
                        push_toast(
                            &proxy_main,
                            "ok",
                            if en {
                                "Settings saved and rescanned"
                            } else {
                                "设置已保存并重新扫描"
                            },
                        );
                    }
                    "pick_steam_dir" => {
                        let title = if is_en_mode(&state) {
                            "Select Steam installation folder"
                        } else {
                            "选择 Steam 安装根目录"
                        };
                        if let Some(dir) = pick_folder_dialog(hwnd_raw as _, title) {
                            let en = is_en_mode(&state);
                            {
                                let mut g = state.lock().unwrap();
                                g.config.steam_path_override = dir;
                                save_config(&g.config);
                            }
                            refresh_steam_and_match_async(Arc::clone(&state), proxy_main.clone());
                            push_toast(
                                &proxy_main,
                                "ok",
                                if en {
                                    "Steam directory updated and rescanned"
                                } else {
                                    "已更新 Steam 根目录并重扫"
                                },
                            );
                        }
                    }
                    "check_update" => {
                        let (api_base, en) = {
                            let g = state.lock().unwrap();
                            (g.config.api_base.clone(), resolve_effective_lang(&g.config.lang) == "en")
                        };
                        let st = Arc::clone(&state);
                        let p = proxy_main.clone();
                        std::thread::spawn(move || match fetch_update_info(&api_base) {
                            Ok(info) => {
                                if is_newer_version(&info.version, APP_VERSION) {
                                    {
                                        let mut g = st.lock().unwrap();
                                        g.pending_update = Some(info.clone());
                                    }
                                    push_event(
                                        &p,
                                        "onUpdateAvailable",
                                        serde_json::json!({ "info": info, "open_modal": true }),
                                    );
                                } else {
                                    push_toast(
                                        &p,
                                        "ok",
                                        &if en {
                                            format!("Already on the latest version v{}", APP_VERSION)
                                        } else {
                                            format!("已是最新版 v{}", APP_VERSION)
                                        },
                                    );
                                }
                            }
                            Err(_) => push_toast(
                                &p,
                                "warn",
                                if en {
                                    "Update check failed — please try again later"
                                } else {
                                    "检查更新失败，请稍后重试"
                                },
                            ),
                        });
                    }
                    "perform_self_update" => {
                        let (info_opt, en) = {
                            let g = state.lock().unwrap();
                            (g.pending_update.clone(), resolve_effective_lang(&g.config.lang) == "en")
                        };
                        let p = proxy_main.clone();
                        std::thread::spawn(move || {
                            let Some(info) = info_opt else {
                                push_event(&p, "onUpdateDone", serde_json::json!({ "ok": false }));
                                return;
                            };
                            let exe_url = info.exe_url.trim().to_string();
                            let fallback_web = if info.download_url.trim().is_empty() {
                                "https://www.tweakcove.com/".to_string()
                            } else {
                                info.download_url.clone()
                            };
                            if exe_url.is_empty() {
                                open_target(&fallback_web);
                                push_event(&p, "onUpdateDone", serde_json::json!({ "ok": false }));
                                return;
                            }
                            let Ok(cur_exe) = std::env::current_exe() else {
                                open_target(&fallback_web);
                                push_event(&p, "onUpdateDone", serde_json::json!({ "ok": false }));
                                return;
                            };
                            let new_exe = cur_exe.with_extension("exe.new");
                            let old_exe = cur_exe.with_extension("exe.old");

                            let p_prog = p.clone();
                            let dl = http_download_to_file_with_progress(
                                &exe_url,
                                &new_exe,
                                1_050_000,
                                60_000,
                                move |pct| {
                                    push_event(
                                        &p_prog,
                                        "onUpdateProgress",
                                        serde_json::json!({ "percent": pct }),
                                    );
                                },
                            );
                            match dl {
                                Ok(bytes) if bytes > 100_000 => {
                                    // Verify MZ PE signature + optional SHA-256
                                    let valid_mz = fs::read(&new_exe)
                                        .map(|b| b.len() > 2 && &b[0..2] == b"MZ")
                                        .unwrap_or(false);
                                    if !valid_mz {
                                        let _ = fs::remove_file(&new_exe);
                                        push_event(&p, "onUpdateDone", serde_json::json!({ "ok": false }));
                                        push_toast(
                                            &p,
                                            "warn",
                                            if en {
                                                "Invalid update package — replacement cancelled"
                                            } else {
                                                "更新包格式异常，已取消替换"
                                            },
                                        );
                                        return;
                                    }
                                    if !info.exe_sha256.trim().is_empty() {
                                        if let Ok(actual) = sha256_file(&new_exe) {
                                            if !actual.eq_ignore_ascii_case(info.exe_sha256.trim()) {
                                                let _ = fs::remove_file(&new_exe);
                                                push_event(&p, "onUpdateDone", serde_json::json!({ "ok": false }));
                                                push_toast(
                                                    &p,
                                                    "warn",
                                                    if en {
                                                        "Update checksum mismatch — install cancelled"
                                                    } else {
                                                        "更新包校验不通过，已取消安装"
                                                    },
                                                );
                                                return;
                                            }
                                        }
                                    }
                                    push_event(&p, "onUpdateProgress", serde_json::json!({ "percent": 100 }));
                                    let _ = fs::remove_file(&old_exe);
                                    if fs::rename(&cur_exe, &old_exe).is_err() {
                                        let _ = fs::remove_file(&new_exe);
                                        open_target(&fallback_web);
                                        push_event(&p, "onUpdateDone", serde_json::json!({ "ok": false }));
                                        push_toast(
                                            &p,
                                            "warn",
                                            if en {
                                                "No write permission here — opened download page instead"
                                            } else {
                                                "当前目录无替换权限，已为你打开页面下载新版"
                                            },
                                        );
                                        return;
                                    }
                                    if fs::rename(&new_exe, &cur_exe).is_err() {
                                        let _ = fs::rename(&old_exe, &cur_exe);
                                        let _ = fs::remove_file(&new_exe);
                                        push_event(&p, "onUpdateDone", serde_json::json!({ "ok": false }));
                                        push_toast(
                                            &p,
                                            "warn",
                                            if en {
                                                "Failed to apply update — rolled back safely"
                                            } else {
                                                "写入新版失败，已自动回滚"
                                            },
                                        );
                                        return;
                                    }
                                    let _ = launch_exe_with_arg(&cur_exe, "--updated");
                                    let _ = p.send_event(UiEvent::QuitCompletely);
                                }
                                Ok(_) => {
                                    let _ = fs::remove_file(&new_exe);
                                    push_event(&p, "onUpdateDone", serde_json::json!({ "ok": false }));
                                    push_toast(
                                        &p,
                                        "warn",
                                        if en {
                                            "Downloaded update is incomplete — please try again"
                                        } else {
                                            "更新包不完整，请稍后重试"
                                        },
                                    );
                                }
                                Err(e) => {
                                    let _ = fs::remove_file(&new_exe);
                                    push_event(&p, "onUpdateDone", serde_json::json!({ "ok": false }));
                                    push_toast(
                                        &p,
                                        "warn",
                                        &if en {
                                            format!("Update download failed: {}", e)
                                        } else {
                                            format!("下载更新失败：{}", e)
                                        },
                                    );
                                }
                            }
                        });
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    });
}
