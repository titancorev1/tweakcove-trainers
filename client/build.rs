use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=app.manifest");

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let manifest = manifest_dir.join("app.manifest");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let ico_path = out_dir.join("app.ico");
    let rc_path = out_dir.join("app.rc");
    let res_path = out_dir.join("app.res");

    let ico_bytes = build_multi_res_ico();
    if fs::write(&ico_path, ico_bytes).is_ok() {
        let rc_text = concat!(
            "1 ICON \"app.ico\"\r\n",
            "1 VERSIONINFO\r\n",
            "FILEVERSION 1,0,2,0\r\n",
            "PRODUCTVERSION 1,0,2,0\r\n",
            "FILEFLAGSMASK 0x3fL\r\n",
            "FILEFLAGS 0x0L\r\n",
            "FILEOS 0x40004L\r\n",
            "FILETYPE 0x1L\r\n",
            "FILESUBTYPE 0x0L\r\n",
            "BEGIN\r\n",
            "    BLOCK \"StringFileInfo\"\r\n",
            "    BEGIN\r\n",
            "        BLOCK \"040904b0\"\r\n",
            "        BEGIN\r\n",
            "            VALUE \"CompanyName\", \"TweakCove\"\r\n",
            "            VALUE \"FileDescription\", \"TweakCove Steam Single-Player Trainer Manager\"\r\n",
            "            VALUE \"FileVersion\", \"1.0.2.0\"\r\n",
            "            VALUE \"InternalName\", \"TweakCove\"\r\n",
            "            VALUE \"LegalCopyright\", \"Copyright (C) 2026 TweakCove\"\r\n",
            "            VALUE \"OriginalFilename\", \"TweakCove.exe\"\r\n",
            "            VALUE \"ProductName\", \"TweakCove\"\r\n",
            "            VALUE \"ProductVersion\", \"1.0.2.0\"\r\n",
            "        END\r\n",
            "    END\r\n",
            "    BLOCK \"VarFileInfo\"\r\n",
            "    BEGIN\r\n",
            "        VALUE \"Translation\", 0x409, 1200\r\n",
            "    END\r\n",
            "END\r\n",
        );
        if fs::write(&rc_path, rc_text).is_ok() {
            if let Some(rc_exe) = find_windows_rc_exe() {
                let status = Command::new(&rc_exe)
                    .current_dir(&out_dir)
                    .args(["/nologo", "/fo"])
                    .arg(&res_path)
                    .arg(&rc_path)
                    .status();
                if matches!(status, Ok(s) if s.success()) && res_path.is_file() {
                    println!("cargo:rustc-link-arg-bins={}", res_path.display());
                }
            }
        }
    }
}

fn find_windows_rc_exe() -> Option<PathBuf> {
    if let Ok(out) = Command::new("where.exe").arg("rc.exe").output() {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            if let Some(first) = txt.lines().map(str::trim).find(|l| !l.is_empty()) {
                let p = PathBuf::from(first);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    let mut roots = Vec::new();
    for env_key in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Ok(pf) = env::var(env_key) {
            roots.push(PathBuf::from(pf).join("Windows Kits").join("10").join("bin"));
        }
    }
    roots.push(PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin"));

    let mut found = Vec::new();
    for root in roots {
        let Ok(entries) = fs::read_dir(&root) else { continue };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() { continue }
            for arch in ["x64", "x86"] {
                let rc = p.join(arch).join("rc.exe");
                if rc.is_file() { found.push(rc); }
            }
        }
    }
    found.sort();
    found.pop()
}

/// Crisp TweakCove icon: deep carbon rounded square + titanium white T + emerald C accent.
fn render_icon_rgba(size: usize) -> Vec<u8> {
    let mut out = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32;
            let v = (y as f32 + 0.5) / size as f32;
            let dx = (u - 0.5).abs() - 0.30;
            let dy = (v - 0.5).abs() - 0.30;
            let dist = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - 0.16;
            let alpha = if dist <= -0.015 {
                1.0
            } else if dist <= 0.015 {
                1.0 - (dist + 0.015) / 0.03
            } else {
                0.0
            };

            let (mut r, mut g, mut b) = (
                14.0 + 10.0 * (1.0 - v),
                17.0 + 13.0 * (1.0 - v),
                24.0 + 18.0 * (1.0 - v),
            );
            if dist > -0.045 && dist < -0.01 {
                r = 46.0;
                g = 56.0;
                b = 74.0;
            }

            // White T bar + stem
            let t_bar = v >= 0.27 && v <= 0.37 && u >= 0.25 && u <= 0.75;
            let t_stem = u >= 0.45 && u <= 0.55 && v >= 0.27 && v <= 0.75;
            if t_bar || t_stem {
                r = 242.0;
                g = 244.0;
                b = 248.0;
            }

            // Emerald accent arc at bottom-right
            let cx = u - 0.62;
            let cy = v - 0.63;
            let rad = (cx * cx + cy * cy).sqrt();
            if rad >= 0.10 && rad <= 0.175 && (cx >= -0.02 || cy >= 0.02) && !(cx > 0.06 && cy < -0.04) {
                r = 52.0;
                g = 211.0;
                b = 153.0;
            }

            let idx = (y * size + x) * 4;
            out[idx] = r.clamp(0.0, 255.0) as u8;
            out[idx + 1] = g.clamp(0.0, 255.0) as u8;
            out[idx + 2] = b.clamp(0.0, 255.0) as u8;
            out[idx + 3] = (alpha * 255.0).clamp(0.0, 255.0) as u8;
        }
    }
    out
}

fn rgba_to_bmp_ico_entry(size: usize, rgba: &[u8]) -> Vec<u8> {
    let mut dib = Vec::new();
    dib.extend_from_slice(&40u32.to_le_bytes());
    dib.extend_from_slice(&(size as i32).to_le_bytes());
    dib.extend_from_slice(&((size * 2) as i32).to_le_bytes());
    dib.extend_from_slice(&1u16.to_le_bytes());
    dib.extend_from_slice(&32u16.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&((size * size * 4) as u32).to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());

    for y in (0..size).rev() {
        for x in 0..size {
            let i = (y * size + x) * 4;
            dib.push(rgba[i + 2]);
            dib.push(rgba[i + 1]);
            dib.push(rgba[i]);
            dib.push(rgba[i + 3]);
        }
    }
    let mask_row_bytes = ((size + 31) / 32) * 4;
    dib.resize(dib.len() + mask_row_bytes * size, 0);
    dib
}

fn build_multi_res_ico() -> Vec<u8> {
    let sizes = [16usize, 32, 48, 64];
    let entries: Vec<(usize, Vec<u8>)> = sizes
        .iter()
        .map(|&s| (s, rgba_to_bmp_ico_entry(s, &render_icon_rgba(s))))
        .collect();
    let mut ico = Vec::new();
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    let mut offset = 6 + entries.len() * 16;
    for (s, data) in &entries {
        ico.push(if *s >= 256 { 0 } else { *s as u8 });
        ico.push(if *s >= 256 { 0 } else { *s as u8 });
        ico.push(0);
        ico.push(0);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
        ico.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += data.len();
    }
    for (_, data) in entries {
        ico.extend_from_slice(&data);
    }
    ico
}
