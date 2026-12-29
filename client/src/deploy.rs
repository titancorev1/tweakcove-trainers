//! Hardened Trainer installer, version-checked updater, pre-checked uninstaller,
//! and non-Steam zero-maintenance manual installer.
//! - 100% pure-Rust in-process ZIP extraction (zero PowerShell / zero 7z.exe)
//! - Live 0..100% progress callback for the Gemini 6-dot button spinner
//! - Pre-flight file-lock check before uninstall (no half-deleted broken states)
//! - Friendly UAC guidance on C:\Program Files PermissionDenied errors

use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use crate::config::{downloads_cache_dir, TrainerCatalogItem};
use crate::sha256::sha256_file;
use crate::steam::{normalize_display_version, BackupManifest};
use crate::win_api::{decode_text_auto, http_download_to_file_with_progress, is_process_running};
use crate::zip_util::extract_zip_in_process;

#[derive(Debug, Default, Deserialize)]
struct InnerLaunch {
    #[serde(default)]
    user_instructions: String,
}

#[derive(Debug, Default, Deserialize)]
struct InnerPatchJson {
    #[serde(default)]
    appid: i32,
    #[serde(default)]
    version: String,
    #[serde(default)]
    hotkey: String,
    #[serde(default)]
    readme_file: String,
    #[serde(default)]
    target_processes: Vec<String>,
    #[serde(default)]
    launch: Option<InnerLaunch>,
}

fn is_meta_only_entry(rel: &str) -> bool {
    let low = rel.replace('/', "\\").to_ascii_lowercase();
    low == "patch.json" || low == "操作指引.png"
}

fn is_readme_entry(rel: &str) -> bool {
    let low = rel.replace('/', "\\").to_ascii_lowercase();
    low == "使用说明.txt" || low == "readme_en.txt"
}

fn friendly_io_err(action: &str, e: std::io::Error, is_en: bool) -> String {
    if e.kind() == ErrorKind::PermissionDenied {
        return if is_en {
            format!(
                "{} was denied by Windows: this folder may require admin rights. Right-click TweakCove and choose 'Run as administrator', then try again.",
                action
            )
        } else {
            format!(
                "{}被系统拒绝：目标目录可能需要管理员权限，请右键 TweakCove 选择「以管理员身份运行」后重试",
                action
            )
        };
    }
    if is_en {
        format!("{} failed: {}", action, e)
    } else {
        format!("{}失败: {}", action, e)
    }
}

fn build_mirror_candidates(item: &TrainerCatalogItem) -> Vec<String> {
    if !item.download_urls.is_empty() {
        return item
            .download_urls
            .iter()
            .filter(|u| !u.trim().is_empty())
            .cloned()
            .collect();
    }
    if item.download_url.contains("/api/download.php") {
        let count = item.mirror_count.max(2);
        let sep = if item.download_url.contains('?') { '&' } else { '?' };
        return (0..count)
            .map(|i| format!("{}{}mirror={}", item.download_url, sep, i))
            .collect();
    }
    if !item.download_url.trim().is_empty() {
        vec![item.download_url.clone()]
    } else {
        Vec::new()
    }
}

fn download_trainer_zip<F: FnMut(u8)>(
    item: &TrainerCatalogItem,
    is_en: bool,
    on_progress: &mut F,
) -> Result<PathBuf, String> {
    let dl_dir = downloads_cache_dir();
    let zip_path = dl_dir.join(format!("{}-trainer.zip", item.appid));
    let tmp_path = dl_dir.join(format!("{}-trainer.zip.part", item.appid));

    // Reuse cached zip ONLY if zip_sha256 matches the latest version's hash
    if !item.zip_sha256.is_empty() && zip_path.is_file() {
        if let Ok(existing) = sha256_file(&zip_path) {
            if existing.eq_ignore_ascii_case(&item.zip_sha256) {
                on_progress(90);
                return Ok(zip_path);
            }
        }
    }

    let candidates = build_mirror_candidates(item);
    if candidates.is_empty() {
        return Err(if is_en {
            "No valid download mirror available".to_string()
        } else {
            "暂无有效下载源".to_string()
        });
    }

    let mut last_err = if is_en {
        String::from("Download failed")
    } else {
        String::from("下载失败")
    };
    for url in candidates {
        match http_download_to_file_with_progress(&url, &tmp_path, item.size, 60_000, |p| {
            on_progress(p);
        }) {
            Ok(bytes) if bytes > 1024 => {
                on_progress(92);
                if !item.zip_sha256.is_empty() {
                    if let Ok(actual) = sha256_file(&tmp_path) {
                        if !actual.eq_ignore_ascii_case(&item.zip_sha256) {
                            let _ = fs::remove_file(&tmp_path);
                            last_err = if is_en {
                                "Package checksum mismatch — install cancelled".to_string()
                            } else {
                                "安装包校验不一致，已取消安装".to_string()
                            };
                            continue;
                        }
                    }
                }
                let _ = fs::remove_file(&zip_path);
                fs::rename(&tmp_path, &zip_path).map_err(|e| {
                    friendly_io_err(if is_en { "Saving package" } else { "保存安装包" }, e, is_en)
                })?;
                return Ok(zip_path);
            }
            Ok(_) => {
                let _ = fs::remove_file(&tmp_path);
                last_err = if is_en {
                    "Downloaded file is incomplete".to_string()
                } else {
                    "下载文件不完整".to_string()
                };
            }
            Err(e) => {
                let _ = fs::remove_file(&tmp_path);
                last_err = e;
            }
        }
    }
    Err(last_err)
}

fn make_staging_dir(appid: &str) -> PathBuf {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("tweakcove_stage_{}_{}", appid, ts))
}

fn check_target_processes(procs: &[String], is_en: bool) -> Result<(), String> {
    for p in procs {
        if is_process_running(p) {
            return Err(if is_en {
                format!("{} is currently running. Please close the game first and try again.", p)
            } else {
                format!("检测到游戏 {} 正在运行，请先关闭游戏再操作", p)
            });
        }
    }
    Ok(())
}

/// Install or update a trainer into a Steam-detected game root (with `.titan_backup/<appid>/`).
pub fn deploy_to_steam_game<F: FnMut(u8)>(
    item: &TrainerCatalogItem,
    game_root: &Path,
    is_en: bool,
    mut on_progress: F,
) -> Result<String, String> {
    if !game_root.is_dir() {
        return Err(if is_en {
            "Game folder does not exist".to_string()
        } else {
            "游戏根目录不存在".to_string()
        });
    }
    on_progress(2);
    let zip_path = download_trainer_zip(item, is_en, &mut on_progress)?;
    on_progress(94);

    let stage_dir = make_staging_dir(&item.appid);
    let res = (|| -> Result<String, String> {
        let entries = extract_zip_in_process(&zip_path, &stage_dir)?;
        on_progress(96);

        let inner_meta: InnerPatchJson = fs::read_to_string(stage_dir.join("patch.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();

        check_target_processes(&inner_meta.target_processes, is_en)?;

        // Cleanly restore previous version first when updating (pre-checked for locks)
        let backup_dir = game_root.join(".titan_backup").join(&item.appid);
        if backup_dir.join("manifest.json").is_file() {
            uninstall_from_steam_game(&item.appid, game_root, is_en)?;
        }

        let files_backup_dir = backup_dir.join("files");
        fs::create_dir_all(&files_backup_dir).map_err(|e| {
            friendly_io_err(if is_en { "Creating backup folder" } else { "创建备份目录" }, e, is_en)
        })?;

        let mut backed_files = Vec::new();
        let mut created_files = Vec::new();

        for rel in &entries {
            if is_meta_only_entry(rel) || is_readme_entry(rel) {
                continue;
            }
            let src = stage_dir.join(rel);
            if !src.is_file() {
                continue;
            }
            let dst = game_root.join(rel);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).map_err(|e| {
                    friendly_io_err(if is_en { "Creating subfolder" } else { "创建子目录" }, e, is_en)
                })?;
            }
            if dst.is_file() {
                let bak = files_backup_dir.join(rel);
                if let Some(bp) = bak.parent() {
                    let _ = fs::create_dir_all(bp);
                }
                fs::copy(&dst, &bak).map_err(|e| {
                    friendly_io_err(if is_en { "Backing up original file" } else { "备份原文件" }, e, is_en)
                })?;
                backed_files.push(rel.clone());
            } else {
                created_files.push(rel.clone());
            }
            fs::copy(&src, &dst).map_err(|e| {
                let act = if is_en {
                    format!("Writing {}", rel)
                } else {
                    format!("写入 {}", rel)
                };
                friendly_io_err(&act, e, is_en)
            })?;
        }
        on_progress(98);

        // Archive bilingual usage guides into `.titan_backup/<appid>/readme.txt` & `readme_en.txt`
        let mut has_readme = false;
        let zh_candidates = [
            if !inner_meta.readme_file.trim().is_empty() {
                Some(inner_meta.readme_file.trim().to_string())
            } else {
                None
            },
            Some("使用说明.txt".to_string()),
            entries
                .iter()
                .find(|e| {
                    let low = e.to_ascii_lowercase();
                    low.ends_with(".txt") && low != "readme_en.txt"
                })
                .cloned(),
        ];
        for cand in zh_candidates.into_iter().flatten() {
            let rp = stage_dir.join(&cand);
            if rp.is_file() {
                if let Ok(bytes) = fs::read(&rp) {
                    let utf8_txt = decode_text_auto(&bytes);
                    if !utf8_txt.trim().is_empty() {
                        let _ = fs::write(backup_dir.join("readme.txt"), utf8_txt);
                        has_readme = true;
                        break;
                    }
                }
            }
        }
        if let Some(en_cand) = entries
            .iter()
            .find(|e| e.eq_ignore_ascii_case("README_EN.txt"))
            .cloned()
        {
            let rp = stage_dir.join(&en_cand);
            if rp.is_file() {
                if let Ok(bytes) = fs::read(&rp) {
                    let utf8_txt = decode_text_auto(&bytes);
                    if !utf8_txt.trim().is_empty() {
                        let _ = fs::write(backup_dir.join("readme_en.txt"), utf8_txt);
                        has_readme = true;
                    }
                }
            }
        }

        let clean_ver = item
            .version
            .trim()
            .trim_start_matches(['v', 'V'])
            .to_string();
        let fallback_inst = inner_meta
            .launch
            .as_ref()
            .map(|l| l.user_instructions.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                format!(
                    "安装完成！正常启动游戏，进入游戏后随时按 【{}】 呼出或隐藏修改器面板。",
                    item.hotkey
                )
            });

        let manifest = BackupManifest {
            appid: item.appid.parse::<i32>().unwrap_or(inner_meta.appid),
            patch_name: item.name.clone(),
            backup_time: format!(
                "{}",
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0)
            ),
            backed_files,
            created_files,
            item_type: "trainer".to_string(),
            version: if clean_ver.is_empty() {
                inner_meta.version
            } else {
                clean_ver
            },
            hotkey: if item.hotkey.is_empty() {
                inner_meta.hotkey
            } else {
                item.hotkey.clone()
            },
            launch_mode: "steam".to_string(),
            launch_exe: String::new(),
            launch_instructions: fallback_inst,
            has_readme,
        };

        let m_json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
        fs::write(backup_dir.join("manifest.json"), m_json).map_err(|e| {
            friendly_io_err(if is_en { "Writing install record" } else { "写入安装记录" }, e, is_en)
        })?;

        on_progress(100);
        Ok(normalize_display_version(&manifest.version))
    })();

    let _ = fs::remove_dir_all(&stage_dir);
    res
}

/// Pre-checked uninstall: verifies ALL files are unlocked BEFORE deleting anything.
pub fn uninstall_from_steam_game(appid: &str, game_root: &Path, is_en: bool) -> Result<(), String> {
    let backup_dir = game_root.join(".titan_backup").join(appid);
    let manifest_path = backup_dir.join("manifest.json");
    if !manifest_path.is_file() {
        return Err(if is_en {
            "Install record not found — it may already have been removed manually".to_string()
        } else {
            "未找到安装记录，可能已手动卸载".to_string()
        });
    }
    let text = fs::read_to_string(&manifest_path).map_err(|e| {
        if is_en {
            format!("Failed to read install record: {}", e)
        } else {
            format!("读取记录失败: {}", e)
        }
    })?;
    let manifest: BackupManifest = serde_json::from_str(&text).map_err(|e| {
        if is_en {
            format!("Install record is corrupted: {}", e)
        } else {
            format!("记录格式损坏: {}", e)
        }
    })?;

    // Pre-flight lock check: ensure no created/backed file is currently held open by a running game
    for rel in manifest.created_files.iter().chain(manifest.backed_files.iter()) {
        let p = game_root.join(rel);
        if p.is_file() {
            if let Err(e) = OpenOptions::new().write(true).open(&p) {
                if e.kind() == ErrorKind::PermissionDenied {
                    return Err(if is_en {
                        format!(
                            "Cannot modify {} (in use or requires admin rights). Close the game and try again.",
                            rel
                        )
                    } else {
                        format!(
                            "文件 {} 无法修改（可能正被游戏占用或需要管理员权限），请先关闭游戏后重试",
                            rel
                        )
                    });
                }
                return Err(if is_en {
                    format!("{} is currently locked. Please close the game completely before uninstalling.", rel)
                } else {
                    format!("文件 {} 正被占用，请先完全关闭游戏后再点卸载", rel)
                });
            }
        }
    }

    for rel in &manifest.created_files {
        let p = game_root.join(rel);
        if p.is_file() {
            fs::remove_file(&p).map_err(|e| {
                let act = if is_en {
                    format!("Removing {}", rel)
                } else {
                    format!("删除 {}", rel)
                };
                friendly_io_err(&act, e, is_en)
            })?;
        }
    }

    let files_backup_dir = backup_dir.join("files");
    for rel in &manifest.backed_files {
        let bak = files_backup_dir.join(rel);
        let dst = game_root.join(rel);
        if bak.is_file() {
            fs::copy(&bak, &dst).map_err(|e| {
                let act = if is_en {
                    format!("Restoring {}", rel)
                } else {
                    format!("还原 {}", rel)
                };
                friendly_io_err(&act, e, is_en)
            })?;
        }
    }

    let _ = fs::remove_dir_all(&backup_dir);
    let root_bak = game_root.join(".titan_backup");
    if let Ok(mut rd) = fs::read_dir(&root_bak) {
        if rd.next().is_none() {
            let _ = fs::remove_dir(&root_bak);
        }
    }
    Ok(())
}

/// Non-Steam zero-maintenance fallback: extract trainer files directly into user-picked folder.
pub fn manual_install_to_folder<F: FnMut(u8)>(
    item: &TrainerCatalogItem,
    target_dir: &Path,
    is_en: bool,
    mut on_progress: F,
) -> Result<usize, String> {
    if !target_dir.is_dir() {
        return Err(if is_en {
            "Selected folder is invalid".to_string()
        } else {
            "所选目录无效".to_string()
        });
    }
    on_progress(2);
    let zip_path = download_trainer_zip(item, is_en, &mut on_progress)?;
    on_progress(94);

    let stage_dir = make_staging_dir(&item.appid);
    let res = (|| -> Result<usize, String> {
        let entries = extract_zip_in_process(&zip_path, &stage_dir)?;
        on_progress(97);
        let mut written = 0usize;
        for rel in &entries {
            if is_meta_only_entry(rel) || is_readme_entry(rel) {
                continue;
            }
            let src = stage_dir.join(rel);
            if !src.is_file() {
                continue;
            }
            let dst = target_dir.join(rel);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).map_err(|e| {
                    friendly_io_err(if is_en { "Creating folder" } else { "创建目录" }, e, is_en)
                })?;
            }
            fs::copy(&src, &dst).map_err(|e| {
                let act = if is_en {
                    format!("Writing {}", rel)
                } else {
                    format!("写入 {}", rel)
                };
                friendly_io_err(&act, e, is_en)
            })?;
            written += 1;
        }
        on_progress(100);
        Ok(written)
    })();

    let _ = fs::remove_dir_all(&stage_dir);
    res
}
