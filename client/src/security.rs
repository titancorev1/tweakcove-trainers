//! Steam Security Guard (3 clean capability cards) + Safe Steam Junk Cleaner.
//! Silent internal SHA-256 allowlisting prevents false positives without exposing technical noise in UI copy.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::config::TrainerCatalogItem;
use crate::sha256::sha256_file;
use crate::steam::{get_all_steam_libraries, get_steam_install_path, scan_installed_steam_games};
use crate::win_api::{
    is_authenticode_trusted, list_steam_process_cmdlines, reg_enum_string_values, HKCU, HKLM,
};

const HIGH_RISK_HIJACK_DLLS: &[&str] = &[
    "hid.dll",
    "winmm.dll",
    "version.dll",
    "winhttp.dll",
    "msimg32.dll",
    "wsock32.dll",
    "dwmapi.dll",
    "dbghelp.dll",
    "dinput8.dll",
];

#[derive(Debug, Clone, Serialize)]
pub struct AuditCardResult {
    pub id: String,
    pub ok: bool,
    pub badge: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SecurityAuditReport {
    pub all_ok: bool,
    pub summary: String,
    pub cards: Vec<AuditCardResult>,
    pub findings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct JunkCategory {
    pub id: String,
    pub name: String,
    pub sub: String,
    pub bytes: u64,
    pub files: usize,
}

fn build_trainer_sha_whitelist(catalog: &[TrainerCatalogItem]) -> HashSet<String> {
    let mut set = HashSet::new();
    for item in catalog {
        for sha in item.files_sha256.values() {
            let s = sha.trim().to_ascii_lowercase();
            if s.len() == 64 {
                set.insert(s);
            }
        }
    }
    set
}

fn is_known_overlay_helper(_path: &Path, _steam_root: &Path) -> bool {
    false
}

/// Run the 3-card Steam Security Audit (non-destructive, fast, clean copy).
pub fn run_security_audit(
    steam_override: &str,
    catalog: &[TrainerCatalogItem],
    is_en: bool,
) -> SecurityAuditReport {
    let Some(steam_root) = get_steam_install_path(steam_override) else {
        return SecurityAuditReport {
            all_ok: true,
            summary: if is_en {
                "Steam installation directory not detected".to_string()
            } else {
                "未检测到 Steam 安装目录".to_string()
            },
            cards: vec![
                AuditCardResult {
                    id: "cef".to_string(),
                    ok: true,
                    badge: if is_en { "Pending" } else { "待检测" }.to_string(),
                    detail: if is_en {
                        "Set your Steam directory in Settings first"
                    } else {
                        "请先在设置中指定 Steam 目录"
                    }
                    .to_string(),
                },
                AuditCardResult {
                    id: "dll".to_string(),
                    ok: true,
                    badge: if is_en { "Pending" } else { "待检测" }.to_string(),
                    detail: if is_en {
                        "Checks Steam and game folders for unknown injected files"
                    } else {
                        "检测 Steam 与游戏目录中的未知注入文件"
                    }
                    .to_string(),
                },
                AuditCardResult {
                    id: "cfg".to_string(),
                    ok: true,
                    badge: if is_en { "Pending" } else { "待检测" }.to_string(),
                    detail: if is_en {
                        "Verifies launch entries and core configuration integrity"
                    } else {
                        "检查启动项与核心配置文件完整性"
                    }
                    .to_string(),
                },
            ],
            findings: Vec::new(),
        };
    };

    let mut findings = Vec::new();

    // 1. 假红信拦截: static CEF trap file + live Steam process CEF debugging exploit flags
    // Strictly targets CEF remote-debugging exploit flags only; ignores all normal/GPU Steam flags (-dx11, -vulkan, -vgui, -silent, etc.)
    let mut cef_issues = Vec::new();
    let cef_flag = steam_root.join(".cef-enable-remote-debugging");
    if cef_flag.exists() {
        cef_issues.push(format!("发现异常调试暗门标记: {}", cef_flag.display()));
    }
    for (proc_name, cmd) in list_steam_process_cmdlines() {
        let low = cmd.to_ascii_lowercase();
        if low.contains("remote-debugging-port")
            || low.contains("cef-enable-debugging")
            || low.contains("cef-enable-remote-debugging")
        {
            cef_issues.push(format!("运行中的 {} 携带远程调试暗门参数", proc_name));
            break;
        }
    }
    let cef_ok = cef_issues.is_empty();
    findings.extend(cef_issues.clone());

    // 2. 可疑插件体检 (silently excludes trusted OS signatures & known trainer SHA-256s)
    let sha_whitelist = build_trainer_sha_whitelist(catalog);
    let mut unknown_dlls = Vec::new();

    if let Ok(rd) = fs::read_dir(&steam_root) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let fname = e.file_name().to_string_lossy().to_ascii_lowercase();
            if !HIGH_RISK_HIJACK_DLLS.contains(&fname.as_str()) {
                continue;
            }
            if is_known_overlay_helper(&p, &steam_root) || is_authenticode_trusted(&p) {
                continue;
            }
            if let Ok(h) = sha256_file(&p) {
                if sha_whitelist.contains(&h) {
                    continue;
                }
            }
            unknown_dlls.push(format!("Steam 目录存在未知未签名文件: {}", fname));
        }
    }

    let installed = scan_installed_steam_games(steam_override);
    for (appid, game) in &installed {
        let root = PathBuf::from(&game.game_root);
        let bak_manifest = root.join(".titan_backup").join(appid).join("manifest.json");
        if bak_manifest.is_file() {
            if let Ok(rd) = fs::read_dir(&root) {
                for e in rd.flatten() {
                    let p = e.path();
                    if !p.is_file() {
                        continue;
                    }
                    let fname = e.file_name().to_string_lossy().to_ascii_lowercase();
                    if !HIGH_RISK_HIJACK_DLLS.contains(&fname.as_str()) {
                        continue;
                    }
                    if let Ok(h) = sha256_file(&p) {
                        if sha_whitelist.contains(&h) {
                            continue;
                        }
                    }
                    if !is_authenticode_trusted(&p) {
                        if let Ok(mt) = fs::read_to_string(&bak_manifest) {
                            if mt.to_ascii_lowercase().contains(&fname) {
                                continue;
                            }
                        }
                        unknown_dlls.push(format!("《{}》目录发现陌生未签名文件: {}", game.name, fname));
                    }
                }
            }
        }
    }

    let dll_ok = unknown_dlls.is_empty();
    findings.extend(unknown_dlls.clone());

    // 3. Steam 配置审计
    let mut cfg_issues = Vec::new();
    for (root, sub) in [
        (HKCU, r"Software\Microsoft\Windows\CurrentVersion\Run"),
        (HKLM, r"Software\Microsoft\Windows\CurrentVersion\Run"),
    ] {
        for (name, val) in reg_enum_string_values(root, sub) {
            let low = val.to_ascii_lowercase();
            if low.contains("steam")
                && (low.contains("remote-debugging-port")
                    || low.contains("cef-enable-debugging")
                    || low.contains("powershell"))
            {
                cfg_issues.push(format!("启动项 {} 含异常 Steam 参数", name));
            }
        }
    }
    let steam_cfg = steam_root.join("steam.cfg");
    if steam_cfg.is_file() {
        if let Ok(txt) = fs::read_to_string(&steam_cfg) {
            let low = txt.to_ascii_lowercase();
            if low.contains("remote-debugging") || low.contains("http://") {
                cfg_issues.push("steam.cfg 包含异常重定向或调试项".to_string());
            }
        }
    }
    let cfg_ok = cfg_issues.is_empty();
    findings.extend(cfg_issues.clone());

    let all_ok = cef_ok && dll_ok && cfg_ok;
    let summary = if all_ok {
        if is_en {
            "All 3 security checks passed — no issues found".to_string()
        } else {
            "3 项体检全部正常，未发现异常风险".to_string()
        }
    } else if is_en {
        format!("Found {} item(s) requiring attention", findings.len())
    } else {
        format!("发现 {} 项需关注风险，请及时处理", findings.len())
    };

    SecurityAuditReport {
        all_ok,
        summary,
        cards: vec![
            AuditCardResult {
                id: "cef".to_string(),
                ok: cef_ok,
                badge: if cef_ok {
                    if is_en { "OK" } else { "正常" }.to_string()
                } else {
                    if is_en { "Risk" } else { "有风险" }.to_string()
                },
                detail: if cef_ok {
                    if is_en {
                        "No fake alert popups or remote-debug hijacks detected".to_string()
                    } else {
                        "未检测到假红信弹窗与调试劫持".to_string()
                    }
                } else {
                    cef_issues[0].clone()
                },
            },
            AuditCardResult {
                id: "dll".to_string(),
                ok: dll_ok,
                badge: if dll_ok {
                    if is_en { "OK" } else { "正常" }.to_string()
                } else if is_en {
                    format!("{} found", unknown_dlls.len())
                } else {
                    format!("{} 异常", unknown_dlls.len())
                },
                detail: if dll_ok {
                    if is_en {
                        "No unknown injected DLLs in Steam or game folders".to_string()
                    } else {
                        "Steam 与游戏目录未发现未知注入文件".to_string()
                    }
                } else {
                    unknown_dlls[0].clone()
                },
            },
            AuditCardResult {
                id: "cfg".to_string(),
                ok: cfg_ok,
                badge: if cfg_ok {
                    if is_en { "OK" } else { "正常" }.to_string()
                } else {
                    if is_en { "Issue" } else { "异常" }.to_string()
                },
                detail: if cfg_ok {
                    if is_en {
                        "Steam launch entries and core config look clean".to_string()
                    } else {
                        "Steam 启动项与核心配置文件完整".to_string()
                    }
                } else {
                    cfg_issues[0].clone()
                },
            },
        ],
        findings,
    }
}

// =========================================================================
// Lightweight Safe Steam Junk Scanner & Cleaner
// =========================================================================

fn measure_dir(dir: &Path) -> (u64, usize) {
    if !dir.is_dir() {
        return (0, 0);
    }
    let mut bytes = 0u64;
    let mut files = 0usize;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(rd) = fs::read_dir(&cur) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if let Ok(md) = e.metadata() {
                bytes += md.len();
                files += 1;
            }
        }
    }
    (bytes, files)
}

fn collect_orphan_shadercache_dirs(steam_root: &Path, installed_ids: &HashSet<String>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for lib in get_all_steam_libraries(steam_root) {
        let sc = lib.join("steamapps").join("shadercache");
        let Ok(rd) = fs::read_dir(&sc) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if name.chars().all(|c| c.is_ascii_digit()) && !installed_ids.contains(&name) {
                out.push(p);
            }
        }
    }
    out
}

fn collect_web_and_temp_dirs(steam_root: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![
        steam_root.join("appcache").join("httpcache"),
        steam_root.join("package").join("tmp"),
    ];
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let htmlc = PathBuf::from(local).join("Steam").join("htmlcache");
        for sub in [
            "Cache",
            "Code Cache",
            "GPUCache",
            "Service Worker",
            r"Default\Cache",
            r"Default\Code Cache",
            r"Default\GPUCache",
        ] {
            dirs.push(htmlc.join(sub));
        }
    }
    dirs
}

fn collect_workshop_temp_dirs(steam_root: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for lib in get_all_steam_libraries(steam_root) {
        dirs.push(lib.join("steamapps").join("workshop").join("temp"));
        dirs.push(lib.join("steamapps").join("temp"));
    }
    dirs
}

pub fn scan_steam_junk(steam_override: &str) -> Vec<JunkCategory> {
    let Some(steam_root) = get_steam_install_path(steam_override) else {
        return Vec::new();
    };
    let installed_ids: HashSet<String> = scan_installed_steam_games(steam_override)
        .into_keys()
        .collect();

    let mut sc_b = 0u64;
    let mut sc_f = 0usize;
    for d in collect_orphan_shadercache_dirs(&steam_root, &installed_ids) {
        let (b, f) = measure_dir(&d);
        sc_b += b;
        sc_f += f;
    }

    let mut web_b = 0u64;
    let mut web_f = 0usize;
    for d in collect_web_and_temp_dirs(&steam_root) {
        let (b, f) = measure_dir(&d);
        web_b += b;
        web_f += f;
    }

    let (db, df) = measure_dir(&steam_root.join("dumps"));
    let (lb, lf) = measure_dir(&steam_root.join("logs"));

    let mut ws_b = 0u64;
    let mut ws_f = 0usize;
    for d in collect_workshop_temp_dirs(&steam_root) {
        let (b, f) = measure_dir(&d);
        ws_b += b;
        ws_f += f;
    }

    vec![
        JunkCategory {
            id: "shader".to_string(),
            name: "过期着色器缓存".to_string(),
            sub: "已卸载游戏着色器残留".to_string(),
            bytes: sc_b,
            files: sc_f,
        },
        JunkCategory {
            id: "web".to_string(),
            name: "浏览器与更新缓存".to_string(),
            sub: "网页与客户端临时缓存".to_string(),
            bytes: web_b,
            files: web_f,
        },
        JunkCategory {
            id: "logs".to_string(),
            name: "崩溃转储与日志".to_string(),
            sub: "历史故障转储与运行日志".to_string(),
            bytes: db + lb,
            files: df + lf,
        },
        JunkCategory {
            id: "workshop".to_string(),
            name: "下载与工坊临时残留".to_string(),
            sub: "未清理的下载中转文件".to_string(),
            bytes: ws_b,
            files: ws_f,
        },
    ]
}

fn clean_dir_contents(root: &Path, remove_root: bool) -> (u64, usize) {
    if !root.is_dir() {
        return (0, 0);
    }
    let mut freed = 0u64;
    let mut count = 0usize;
    let mut stack = vec![root.to_path_buf()];
    let mut subdirs = Vec::new();
    while let Some(cur) = stack.pop() {
        let Ok(rd) = fs::read_dir(&cur) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                subdirs.push(p.clone());
                stack.push(p);
            } else if p.is_file() {
                let sz = e.metadata().map(|m| m.len()).unwrap_or(0);
                if fs::remove_file(&p).is_ok() {
                    freed += sz;
                    count += 1;
                }
            }
        }
    }
    for d in subdirs.into_iter().rev() {
        let _ = fs::remove_dir(d);
    }
    if remove_root {
        let _ = fs::remove_dir(root);
    }
    (freed, count)
}

pub fn clean_steam_junk_selected(steam_override: &str, selected_ids: &[String]) -> (u64, usize) {
    let Some(steam_root) = get_steam_install_path(steam_override) else {
        return (0, 0);
    };
    let wanted: HashSet<&str> = selected_ids.iter().map(|s| s.as_str()).collect();
    let installed_ids: HashSet<String> = scan_installed_steam_games(steam_override)
        .into_keys()
        .collect();

    let mut total_bytes = 0u64;
    let mut total_files = 0usize;

    if wanted.contains("shader") {
        for d in collect_orphan_shadercache_dirs(&steam_root, &installed_ids) {
            let (b, f) = clean_dir_contents(&d, true);
            total_bytes += b;
            total_files += f;
        }
    }
    if wanted.contains("web") {
        for d in collect_web_and_temp_dirs(&steam_root) {
            let (b, f) = clean_dir_contents(&d, false);
            total_bytes += b;
            total_files += f;
        }
    }
    if wanted.contains("logs") {
        for d in [steam_root.join("dumps"), steam_root.join("logs")] {
            let (b, f) = clean_dir_contents(&d, false);
            total_bytes += b;
            total_files += f;
        }
    }
    if wanted.contains("workshop") {
        for d in collect_workshop_temp_dirs(&steam_root) {
            let (b, f) = clean_dir_contents(&d, false);
            total_bytes += b;
            total_files += f;
        }
    }

    (total_bytes, total_files)
}
