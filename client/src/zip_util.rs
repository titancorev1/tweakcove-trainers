//! 100% Pure-Rust in-process ZIP extractor (zero PowerShell, zero 7z.exe, zero subprocesses).
//! Handles both UTF-8 and Windows GBK (CP936) filenames safely and blocks path traversal.

use std::fs::{self, File};
use std::io;
use std::path::Path;

use zip::ZipArchive;

use crate::win_api::decode_text_auto;

pub fn sanitize_archive_rel(raw: &str) -> Option<String> {
    let s = raw.replace('/', "\\").trim().trim_start_matches('\\').to_string();
    if s.is_empty() || s.contains(':') {
        return None;
    }
    let mut parts = Vec::new();
    for part in s.split('\\') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return None;
        }
        parts.push(part);
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("\\"))
    }
}

/// Extract entire ZIP archive in-process and return the list of sanitized relative file paths written.
pub fn extract_zip_in_process(zip_path: &Path, dest_dir: &Path) -> Result<Vec<String>, String> {
    fs::create_dir_all(dest_dir).map_err(|e| format!("创建临时解压目录失败: {}", e))?;
    let file = File::open(zip_path).map_err(|e| format!("无法打开安装包: {}", e))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("安装包损坏或格式无效: {}", e))?;

    let mut extracted = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("读取压缩包条目失败: {}", e))?;
        if entry.is_dir() {
            continue;
        }
        let decoded_name = decode_text_auto(entry.name_raw());
        if decoded_name.ends_with('/') || decoded_name.ends_with('\\') {
            continue;
        }
        let Some(clean_rel) = sanitize_archive_rel(&decoded_name) else {
            continue;
        };
        let out_path = dest_dir.join(&clean_rel);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建子目录失败: {}", e))?;
        }
        let mut out_file =
            File::create(&out_path).map_err(|e| format!("解压写入 {} 失败: {}", clean_rel, e))?;
        io::copy(&mut entry, &mut out_file)
            .map_err(|e| format!("解压 {} 数据流失败: {}", clean_rel, e))?;
        extracted.push(clean_rel);
    }

    if extracted.is_empty() {
        return Err("修改器安装包为空".to_string());
    }
    Ok(extracted)
}
